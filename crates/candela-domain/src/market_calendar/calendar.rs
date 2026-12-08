//! Composition of recurring trading sessions into a weekly market schedule.

use jiff::civil::Date;

use super::{ResolvedSession, SessionResolutionError, SessionTemplate, Weekday};
use thiserror::Error;

const SECONDS_PER_DAY: u32 = 86_400;
const SECONDS_PER_WEEK: u32 = 7 * SECONDS_PER_DAY;

/// A market's weekly schedule, composed of non-overlapping recurring sessions.
///
/// All templates must use the same IANA timezone. Sessions may represent separate
/// trading segments (for example, morning and afternoon) or overnight windows.
/// Holiday and date-specific overrides are intentionally modeled separately.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketCalendar {
    sessions: Vec<SessionTemplate>,
}

impl MarketCalendar {
    /// Creates a market calendar from one or more recurring session templates.
    ///
    /// Rejects empty schedules, mixed timezones, duplicate templates, and any
    /// local-wall-clock overlap across the weekly recurrence, including Sunday to
    /// Monday overnight boundaries.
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
        Ok(Self { sessions })
    }

    /// Returns the IANA timezone shared by all session templates.
    pub fn timezone(&self) -> &super::TimeZoneId {
        self.sessions[0].timezone()
    }

    /// Returns the recurring templates in their original declaration order.
    pub fn sessions(&self) -> &[SessionTemplate] {
        &self.sessions
    }

    /// Resolves all sessions starting on the supplied local Gregorian date.
    ///
    /// The returned intervals are ordered by UTC start instant. An inactive date
    /// returns an empty vector. Resolution also validates the previous and following
    /// local dates, so unresolved adjacent boundaries and DST-induced overnight
    /// overlaps cannot silently invalidate the requested date's UTC timeline.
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
        let current_weekday = Weekday::from_jiff(date.weekday());
        let has_overnight_today = self.sessions.iter().any(|template| {
            template.end_day() == super::SessionEndDay::NextDay
                && template.trading_days().contains(current_weekday)
        });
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

        let mut resolved = Vec::new();
        for (candidate, offset) in dates {
            let candidate_weekday = Weekday::from_jiff(candidate.weekday());
            for template in &self.sessions {
                let relevant = match offset {
                    -1 => template.end_day() == super::SessionEndDay::NextDay,
                    0 => true,
                    1 => true,
                    _ => false,
                } && template.trading_days().contains(candidate_weekday);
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
                    resolved.push((offset == 0, session));
                }
            }
        }
        resolved.sort_unstable_by_key(|(_, session)| session.start_unix_nanoseconds());
        if resolved
            .windows(2)
            .any(|pair| pair[0].1.end_unix_nanoseconds() > pair[1].1.start_unix_nanoseconds())
        {
            return Err(MarketCalendarResolutionError::OverlappingResolvedSessions);
        }
        Ok(resolved
            .into_iter()
            .filter_map(|(starts_on_date, session)| starts_on_date.then_some(session))
            .collect())
    }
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
        let start_time = u32::from(session.start().hour()) * 3_600
            + u32::from(session.start().minute()) * 60
            + u32::from(session.start().second());
        let end_time = u32::from(session.end().hour()) * 3_600
            + u32::from(session.end().minute()) * 60
            + u32::from(session.end().second());
        let duration = match session.end_day() {
            super::SessionEndDay::SameDay => end_time - start_time,
            super::SessionEndDay::NextDay => SECONDS_PER_DAY - start_time + end_time,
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
/// Error returned when a recurring weekly market calendar is invalid.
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
