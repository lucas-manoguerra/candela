//! Composition of recurring trading sessions and date-specific market overrides.

use jiff::{Timestamp, civil::Date, tz::TimeZone};

use crate::market_data::MarketTimestamp;
use thiserror::Error;

use super::{
    ResolvedSession, SessionEndDay, SessionResolutionError, SessionTemplate, TimeZoneId, Weekday,
    date_override::{MarketDateOverride, OverrideSession, TradingDate},
    period::{TradingPeriod, TradingPeriodError, containing_period},
    period_sessions::MarketSessionIter,
    resolve_boundary,
};

const SECONDS_PER_DAY: u32 = 86_400;
const SECONDS_PER_WEEK: u32 = 7 * SECONDS_PER_DAY;

/// A market schedule combining weekly recurring sessions and date-specific replacements.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketCalendar {
    sessions: Vec<SessionTemplate>,
    date_overrides: Vec<MarketDateOverride>,
}

impl MarketCalendar {
    /// Creates a market calendar from one or more recurring session templates.
    ///
    /// Rejects empty schedules, mixed timezones, and recurring local-time overlaps
    /// across the complete weekly cycle, including overnight and week-boundary conflicts.
    pub fn new(
        sessions: impl IntoIterator<Item = SessionTemplate>,
    ) -> Result<Self, MarketCalendarError> {
        let sessions: Vec<_> = sessions.into_iter().collect();
        let Some(first) = sessions.first() else {
            return Err(MarketCalendarError::EmptySchedule);
        };
        if sessions
            .iter()
            .any(|session| session.timezone() != first.timezone())
        {
            return Err(MarketCalendarError::MixedTimezones);
        }
        if has_weekly_overlap(&sessions) {
            return Err(MarketCalendarError::OverlappingSessions);
        }
        Ok(Self {
            sessions,
            date_overrides: Vec::new(),
        })
    }

    /// Adds date-specific schedule replacements, rejecting duplicate override dates.
    ///
    /// An override replaces sessions starting on its date. It does not cancel an
    /// overnight session that began on the preceding date.
    pub fn with_date_overrides(
        mut self,
        overrides: impl IntoIterator<Item = MarketDateOverride>,
    ) -> Result<Self, MarketCalendarError> {
        self.date_overrides.extend(overrides);
        self.date_overrides
            .sort_unstable_by_key(MarketDateOverride::date);
        if self
            .date_overrides
            .windows(2)
            .any(|pair| pair[0].date() == pair[1].date())
        {
            return Err(MarketCalendarError::DuplicateDateOverride);
        }
        Ok(self)
    }

    /// Returns the calendar-aligned local date range containing `date`.
    ///
    /// Day periods are anchored at 1970-01-01, week periods at ISO Monday
    /// 1970-01-05, and month, quarter, and year periods at January 1970.
    /// This computes civil-date alignment only; callers resolve actual sessions
    /// with `resolve_on`, so closures and exceptional schedules remain authoritative.
    pub fn period_containing(
        &self,
        interval: crate::timeframe::CalendarInterval,
        date: TradingDate,
    ) -> Result<TradingPeriod, TradingPeriodError> {
        containing_period(interval, date)
    }
    /// Lazily resolves sessions whose local start dates fall within `period`.
    ///
    /// The iterator resolves one local date at a time and buffers only that date's
    /// sessions. Date-specific closures and replacements are applied by `resolve_on`.
    /// Sessions that began before the period are not included, even if they overlap
    /// its first date; each session belongs to the period containing its local start date.
    /// A resolution error is yielded once and terminates iteration.
    pub fn sessions_in(&self, period: TradingPeriod) -> MarketSessionIter<'_> {
        MarketSessionIter::new(self, period)
    }
    /// Returns the IANA timezone shared by all recurring session templates.
    pub fn timezone(&self) -> &TimeZoneId {
        self.sessions[0].timezone()
    }

    /// Returns the resolved session containing `timestamp`, if any.
    ///
    /// Membership uses the half-open UTC interval `[start, end)`. The lookup
    /// checks sessions starting on the timestamp local date and the preceding
    /// local date, so overnight sessions retain their original trading date.
    pub fn session_containing(
        &self,
        timestamp: MarketTimestamp,
    ) -> Result<Option<ResolvedSession>, MarketCalendarResolutionError> {
        let timezone = TimeZone::get(self.timezone().as_str())
            .map_err(|_| SessionResolutionError::TimezoneUnavailable)?;
        let instant = Timestamp::from_nanosecond(timestamp.as_unix_nanoseconds())
            .map_err(|_| SessionResolutionError::InvalidTimestamp)?;
        let local_date = instant.to_zoned_datetime(timezone).date();
        let mut candidates = self.resolve_on(
            i32::from(local_date.year()),
            u32::try_from(local_date.month()).map_err(|_| SessionResolutionError::InvalidDate)?,
            u32::try_from(local_date.day()).map_err(|_| SessionResolutionError::InvalidDate)?,
        )?;
        if let Ok(previous) = local_date.yesterday() {
            candidates.extend(self.resolve_overnight_on(previous)?);
        }

        let timestamp_ns = timestamp.as_unix_nanoseconds();
        let mut containing = None;
        for session in candidates {
            if session.start_unix_nanoseconds() <= timestamp_ns
                && timestamp_ns < session.end_unix_nanoseconds()
                && containing.replace(session).is_some()
            {
                return Err(MarketCalendarResolutionError::OverlappingResolvedSessions);
            }
        }
        Ok(containing)
    }

    /// Returns the recurring templates in their original declaration order.
    pub fn sessions(&self) -> &[SessionTemplate] {
        &self.sessions
    }

    /// Returns date-specific overrides in ascending date order.
    pub fn date_overrides(&self) -> &[MarketDateOverride] {
        &self.date_overrides
    }

    /// Resolves sessions starting on the supplied local Gregorian date.
    ///
    /// Date-specific replacements take precedence over weekly recurrence. A closure
    /// suppresses sessions starting on that date, but does not truncate an overnight
    /// session that started on the preceding date. Relevant adjacent sessions are
    /// still resolved to detect DST-induced UTC overlaps.
    pub fn resolve_on(
        &self,
        year: i32,
        month: u32,
        day: u32,
    ) -> Result<Vec<ResolvedSession>, MarketCalendarResolutionError> {
        let date = Date::new(
            i16::try_from(year).map_err(|_| SessionResolutionError::InvalidDate)?,
            i8::try_from(month).map_err(|_| SessionResolutionError::InvalidDate)?,
            i8::try_from(day).map_err(|_| SessionResolutionError::InvalidDate)?,
        )
        .map_err(|_| SessionResolutionError::InvalidDate)?;
        let requested_date = trading_date(date)?;
        let current_override = self.override_for(requested_date);
        let has_overnight_today = match current_override {
            Some(rule) => rule
                .sessions()
                .iter()
                .any(|session| session.end_day() == SessionEndDay::NextDay),
            None => self.sessions.iter().any(|template| {
                template.end_day() == SessionEndDay::NextDay
                    && template
                        .trading_days()
                        .contains(Weekday::from_jiff(date.weekday()))
            }),
        };

        let mut dates = Vec::with_capacity(3);
        if let Ok(previous) = date.yesterday() {
            dates.push((previous, -1_i8));
        }
        dates.push((date, 0));
        if has_overnight_today {
            if let Ok(next) = date.tomorrow() {
                dates.push((next, 1));
            }
        }

        let timezone = TimeZone::get(self.timezone().as_str())
            .map_err(|_| SessionResolutionError::TimezoneUnavailable)?;
        let mut resolved = Vec::new();
        for (candidate, offset) in dates {
            let candidate_date = trading_date(candidate)?;
            if let Some(rule) = self.override_for(candidate_date) {
                for session in rule.sessions() {
                    if offset == -1 && session.end_day() != SessionEndDay::NextDay {
                        continue;
                    }
                    if offset == 1 {
                        let Some(latest_end) = latest_overnight_end(&resolved) else {
                            continue;
                        };
                        if !boundary_may_overlap(
                            &timezone,
                            candidate,
                            session.start(),
                            session.dst_disambiguation(),
                            latest_end,
                        )? {
                            continue;
                        }
                    }
                    let value = resolve_override(session, candidate, &timezone)?;
                    resolved.push((
                        offset == 0,
                        session.end_day() == SessionEndDay::NextDay,
                        value,
                    ));
                }
                continue;
            }

            let weekday = Weekday::from_jiff(candidate.weekday());
            for template in &self.sessions {
                if !template.trading_days().contains(weekday) {
                    continue;
                }
                let relevant = match offset {
                    -1 => template.end_day() == SessionEndDay::NextDay,
                    0 => true,
                    1 => {
                        let Some(latest_end) = latest_overnight_end(&resolved) else {
                            continue;
                        };
                        boundary_may_overlap(
                            &timezone,
                            candidate,
                            template.start(),
                            template.dst_disambiguation(),
                            latest_end,
                        )?
                    }
                    _ => false,
                };
                if !relevant {
                    continue;
                }
                if let Some(session) = template.resolve_on(
                    i32::from(candidate.year()),
                    u32::try_from(candidate.month())
                        .map_err(|_| SessionResolutionError::InvalidDate)?,
                    u32::try_from(candidate.day())
                        .map_err(|_| SessionResolutionError::InvalidDate)?,
                )? {
                    resolved.push((
                        offset == 0,
                        template.end_day() == SessionEndDay::NextDay,
                        session,
                    ));
                }
            }
        }
        resolved.sort_unstable_by_key(|(_, _, session)| session.start_unix_nanoseconds());
        if resolved
            .windows(2)
            .any(|pair| pair[0].2.end_unix_nanoseconds() > pair[1].2.start_unix_nanoseconds())
        {
            return Err(MarketCalendarResolutionError::OverlappingResolvedSessions);
        }
        Ok(resolved
            .into_iter()
            .filter_map(|(starts_on_date, _, session)| starts_on_date.then_some(session))
            .collect())
    }
    fn resolve_overnight_on(
        &self,
        date: Date,
    ) -> Result<Vec<ResolvedSession>, MarketCalendarResolutionError> {
        let requested_date = trading_date(date)?;
        if let Some(rule) = self.override_for(requested_date) {
            let timezone = TimeZone::get(self.timezone().as_str())
                .map_err(|_| SessionResolutionError::TimezoneUnavailable)?;
            return rule
                .sessions()
                .iter()
                .filter(|session| session.end_day() == SessionEndDay::NextDay)
                .map(|session| resolve_override(session, date, &timezone).map_err(Into::into))
                .collect();
        }

        let weekday = Weekday::from_jiff(date.weekday());
        self.sessions
            .iter()
            .filter(|template| {
                template.end_day() == SessionEndDay::NextDay
                    && template.trading_days().contains(weekday)
            })
            .map(|template| {
                template
                    .resolve_on(
                        i32::from(date.year()),
                        u32::try_from(date.month())
                            .map_err(|_| SessionResolutionError::InvalidDate)?,
                        u32::try_from(date.day())
                            .map_err(|_| SessionResolutionError::InvalidDate)?,
                    )
                    .map(|session| session.expect("active overnight template resolves"))
                    .map_err(Into::into)
            })
            .collect()
    }

    fn override_for(&self, date: TradingDate) -> Option<&MarketDateOverride> {
        self.date_overrides
            .binary_search_by_key(&date, MarketDateOverride::date)
            .ok()
            .map(|index| &self.date_overrides[index])
    }
}

fn latest_overnight_end(resolved: &[(bool, bool, ResolvedSession)]) -> Option<i128> {
    resolved
        .iter()
        .filter(|(starts_on_date, overnight, _)| *starts_on_date && *overnight)
        .map(|(_, _, session)| session.end_unix_nanoseconds())
        .max()
}

fn boundary_may_overlap(
    timezone: &TimeZone,
    date: Date,
    time: super::LocalTime,
    policy: super::DstDisambiguation,
    latest_overnight_end: i128,
) -> Result<bool, SessionResolutionError> {
    match resolve_boundary(timezone, date, time, policy) {
        Ok(start) => Ok(start <= latest_overnight_end),
        Err(SessionResolutionError::UnresolvableBoundary)
            if policy == super::DstDisambiguation::Reject =>
        {
            let earlier = resolve_boundary(timezone, date, time, super::DstDisambiguation::Earlier);
            let later = resolve_boundary(timezone, date, time, super::DstDisambiguation::Later);
            match (earlier, later) {
                (Ok(earlier), Ok(later))
                    if earlier > latest_overnight_end && later > latest_overnight_end =>
                {
                    Ok(false)
                }
                _ => Err(SessionResolutionError::UnresolvableBoundary),
            }
        }
        Err(error) => Err(error),
    }
}
fn trading_date(date: Date) -> Result<TradingDate, SessionResolutionError> {
    TradingDate::new(
        i32::from(date.year()),
        u8::try_from(date.month()).map_err(|_| SessionResolutionError::InvalidDate)?,
        u8::try_from(date.day()).map_err(|_| SessionResolutionError::InvalidDate)?,
    )
    .map_err(|_| SessionResolutionError::InvalidDate)
}

fn resolve_override(
    session: &OverrideSession,
    date: Date,
    timezone: &TimeZone,
) -> Result<ResolvedSession, SessionResolutionError> {
    let end_date = match session.end_day() {
        SessionEndDay::SameDay => date,
        SessionEndDay::NextDay => date
            .tomorrow()
            .map_err(|_| SessionResolutionError::DateOutOfRange)?,
    };
    let start = resolve_boundary(
        timezone,
        date,
        session.start(),
        session.dst_disambiguation(),
    )?;
    let end = resolve_boundary(
        timezone,
        end_date,
        session.end(),
        session.dst_disambiguation(),
    )?;
    if start >= end {
        return Err(SessionResolutionError::NonPositiveResolvedSession);
    }
    Ok(ResolvedSession::new(
        TradingDate::from_civil(date),
        start,
        end,
    ))
}

fn has_weekly_overlap(sessions: &[SessionTemplate]) -> bool {
    let weekdays = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
    let mut windows = Vec::new();
    for session in sessions {
        let start_time = seconds(session.start());
        let end_time = seconds(session.end());
        let duration = match session.end_day() {
            SessionEndDay::SameDay => end_time - start_time,
            SessionEndDay::NextDay => SECONDS_PER_DAY - start_time + end_time,
        };
        for (day_index, weekday) in weekdays.iter().enumerate() {
            if session.trading_days().contains(*weekday) {
                let start = day_index as u32 * SECONDS_PER_DAY + start_time;
                let end = start + duration;
                if end <= SECONDS_PER_WEEK {
                    windows.push((start, end));
                } else {
                    windows.push((start, SECONDS_PER_WEEK));
                    windows.push((0, end - SECONDS_PER_WEEK));
                }
            }
        }
    }
    windows.sort_unstable_by_key(|window| window.0);
    windows.windows(2).any(|pair| pair[0].1 > pair[1].0)
}

fn seconds(time: super::LocalTime) -> u32 {
    u32::from(time.hour()) * 3_600 + u32::from(time.minute()) * 60 + u32::from(time.second())
}

/// Error returned when a recurring weekly market calendar or its overrides are invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum MarketCalendarError {
    /// At least one recurring session template is required.
    #[error("a market calendar must contain at least one recurring session")]
    EmptySchedule,
    /// Every session template must use the same IANA timezone.
    #[error("all market calendar sessions must use the same timezone")]
    MixedTimezones,
    /// Recurring local-time windows overlap during the weekly cycle.
    #[error("market calendar recurring sessions must not overlap")]
    OverlappingSessions,
    /// More than one date-specific override targets the same local date.
    #[error("a market calendar cannot contain duplicate date overrides")]
    DuplicateDateOverride,
}

/// Error returned when a market calendar cannot be resolved for a concrete date.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum MarketCalendarResolutionError {
    /// A session template could not resolve its local boundaries.
    #[error(transparent)]
    Session(#[from] SessionResolutionError),
    /// DST disambiguation caused resolved UTC session windows to overlap.
    #[error("resolved market calendar sessions overlap in absolute time")]
    OverlappingResolvedSessions,
}
