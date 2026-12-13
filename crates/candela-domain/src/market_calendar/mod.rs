//! Timezone-aware recurring trading-session definitions.
//!
//! Session boundaries use local civil time and resolve to UTC only for a concrete
//! date. Holidays and exceptional sessions belong to a higher-level calendar.

use jiff::{
    civil::{Date, Weekday as JiffWeekday},
    tz::{Disambiguation, TimeZone},
};
use thiserror::Error;

/// An IANA timezone identifier validated against the available timezone database.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct TimeZoneId(String);

impl TimeZoneId {
    /// Creates an identifier such as `America/New_York`.
    pub fn new(value: impl Into<String>) -> Result<Self, TimeZoneIdError> {
        let value = value.into();
        if value.is_empty() || value.trim() != value || TimeZone::get(&value).is_err() {
            return Err(TimeZoneIdError);
        }
        Ok(Self(value))
    }

    /// Returns the IANA identifier exactly as supplied.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Error returned when an IANA timezone identifier is unknown or malformed.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("timezone must be a valid IANA timezone identifier")]
pub struct TimeZoneIdError;

/// A wall-clock time with one-second precision and no timezone or date.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct LocalTime(u32);

impl LocalTime {
    /// Creates a local time, rejecting values outside the 24-hour clock.
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, LocalTimeError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(LocalTimeError);
        }
        Ok(Self(
            u32::from(hour) * 3_600 + u32::from(minute) * 60 + u32::from(second),
        ))
    }
    /// Returns the hour in the range `0..=23`.
    pub const fn hour(self) -> u8 {
        (self.0 / 3_600) as u8
    }
    /// Returns the minute in the range `0..=59`.
    pub const fn minute(self) -> u8 {
        ((self.0 % 3_600) / 60) as u8
    }
    /// Returns the second in the range `0..=59`.
    pub const fn second(self) -> u8 {
        (self.0 % 60) as u8
    }
}

/// Error returned when a local clock component is out of range.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("local time must be a valid 24-hour clock time")]
pub struct LocalTimeError;

/// A weekday in the Gregorian calendar.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Weekday {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday.
    Sunday,
}

impl Weekday {
    const fn index(self) -> u8 {
        match self {
            Self::Monday => 0,
            Self::Tuesday => 1,
            Self::Wednesday => 2,
            Self::Thursday => 3,
            Self::Friday => 4,
            Self::Saturday => 5,
            Self::Sunday => 6,
        }
    }
    fn from_jiff(value: JiffWeekday) -> Self {
        match value {
            JiffWeekday::Monday => Self::Monday,
            JiffWeekday::Tuesday => Self::Tuesday,
            JiffWeekday::Wednesday => Self::Wednesday,
            JiffWeekday::Thursday => Self::Thursday,
            JiffWeekday::Friday => Self::Friday,
            JiffWeekday::Saturday => Self::Saturday,
            JiffWeekday::Sunday => Self::Sunday,
        }
    }
}

/// A non-empty set of weekdays on which a recurring session starts.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TradingDays(u8);

impl TradingDays {
    /// Creates a weekday set. Duplicate entries are ignored.
    pub fn new(days: impl IntoIterator<Item = Weekday>) -> Result<Self, TradingDaysError> {
        let mask = days
            .into_iter()
            .fold(0_u8, |mask, day| mask | (1 << day.index()));
        if mask == 0 {
            return Err(TradingDaysError);
        }
        Ok(Self(mask))
    }
    /// Returns whether the session starts on the given weekday.
    pub const fn contains(self, day: Weekday) -> bool {
        self.0 & (1 << day.index()) != 0
    }
}

/// Error returned when a recurring session has no active weekdays.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("a recurring trading session must include at least one weekday")]
pub struct TradingDaysError;

/// The calendar day on which a session's end boundary occurs relative to its start.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SessionEndDay {
    /// Ends on the local date on which the session starts.
    SameDay,
    /// Ends on the following local calendar date.
    NextDay,
}

/// Policy for resolving a local boundary inside a daylight-saving gap or fold.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DstDisambiguation {
    /// Reject a boundary that does not identify exactly one instant.
    Reject,
    /// Choose the earlier instant for either kind of ambiguity.
    Earlier,
    /// Choose the later instant for either kind of ambiguity.
    Later,
    /// Choose earlier in a fold and later in a gap (RFC 5545 compatible behavior).
    Compatible,
}

impl From<DstDisambiguation> for Disambiguation {
    fn from(value: DstDisambiguation) -> Self {
        match value {
            DstDisambiguation::Reject => Self::Reject,
            DstDisambiguation::Earlier => Self::Earlier,
            DstDisambiguation::Later => Self::Later,
            DstDisambiguation::Compatible => Self::Compatible,
        }
    }
}

/// A weekly recurring session defined by local wall-clock boundaries.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionTemplate {
    timezone: TimeZoneId,
    trading_days: TradingDays,
    start: LocalTime,
    end: LocalTime,
    end_day: SessionEndDay,
    dst_disambiguation: DstDisambiguation,
}

impl SessionTemplate {
    /// Creates a recurring session and validates its same-day or overnight range.
    pub fn new(
        timezone: TimeZoneId,
        trading_days: TradingDays,
        start: LocalTime,
        end: LocalTime,
        end_day: SessionEndDay,
        dst_disambiguation: DstDisambiguation,
    ) -> Result<Self, SessionTemplateError> {
        let valid = match end_day {
            SessionEndDay::SameDay => end > start,
            SessionEndDay::NextDay => end <= start,
        };
        if !valid {
            return Err(SessionTemplateError::InvalidBoundaryOrder);
        }
        Ok(Self {
            timezone,
            trading_days,
            start,
            end,
            end_day,
            dst_disambiguation,
        })
    }
    /// Returns the session's IANA timezone.
    pub const fn timezone(&self) -> &TimeZoneId {
        &self.timezone
    }
    /// Returns the weekdays on which this session starts.
    pub const fn trading_days(&self) -> TradingDays {
        self.trading_days
    }
    /// Returns the local start boundary.
    pub const fn start(&self) -> LocalTime {
        self.start
    }
    /// Returns the local end boundary.
    pub const fn end(&self) -> LocalTime {
        self.end
    }
    /// Returns the explicit daylight-saving disambiguation policy.
    pub const fn dst_disambiguation(&self) -> DstDisambiguation {
        self.dst_disambiguation
    }
    /// Returns whether the end occurs on the same or following date.
    pub const fn end_day(&self) -> SessionEndDay {
        self.end_day
    }

    /// Resolves this session for its local start date, or returns `None` if inactive.
    ///
    /// Boundaries are returned as signed Unix nanoseconds and both use the
    /// explicitly configured DST disambiguation policy.
    pub fn resolve_on(
        &self,
        year: i32,
        month: u32,
        day: u32,
    ) -> Result<Option<ResolvedSession>, SessionResolutionError> {
        let year = i16::try_from(year).map_err(|_| SessionResolutionError::InvalidDate)?;
        let month = i8::try_from(month).map_err(|_| SessionResolutionError::InvalidDate)?;
        let day = i8::try_from(day).map_err(|_| SessionResolutionError::InvalidDate)?;
        let date = Date::new(year, month, day).map_err(|_| SessionResolutionError::InvalidDate)?;
        if !self
            .trading_days
            .contains(Weekday::from_jiff(date.weekday()))
        {
            return Ok(None);
        }
        let timezone = TimeZone::get(self.timezone.as_str())
            .map_err(|_| SessionResolutionError::TimezoneUnavailable)?;
        let end_date = match self.end_day {
            SessionEndDay::SameDay => date,
            SessionEndDay::NextDay => date
                .tomorrow()
                .map_err(|_| SessionResolutionError::DateOutOfRange)?,
        };
        let start = resolve_boundary(&timezone, date, self.start, self.dst_disambiguation)?;
        let end = resolve_boundary(&timezone, end_date, self.end, self.dst_disambiguation)?;
        if start >= end {
            return Err(SessionResolutionError::NonPositiveResolvedSession);
        }
        Ok(Some(ResolvedSession {
            trading_date: TradingDate::from_civil(date),
            start_unix_nanoseconds: start,
            end_unix_nanoseconds: end,
        }))
    }
}

pub(super) fn resolve_boundary(
    timezone: &TimeZone,
    date: Date,
    time: LocalTime,
    policy: DstDisambiguation,
) -> Result<i128, SessionResolutionError> {
    timezone
        .to_ambiguous_zoned_datetime(date.at(
            time.hour() as i8,
            time.minute() as i8,
            time.second() as i8,
            0,
        ))
        .disambiguate(policy.into())
        .map(|value| value.timestamp().as_nanosecond())
        .map_err(|_| SessionResolutionError::UnresolvableBoundary)
}

/// A concrete session interval represented as UTC Unix nanoseconds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResolvedSession {
    trading_date: TradingDate,
    start_unix_nanoseconds: i128,
    end_unix_nanoseconds: i128,
}

impl ResolvedSession {
    pub(super) const fn new(
        trading_date: TradingDate,
        start_unix_nanoseconds: i128,
        end_unix_nanoseconds: i128,
    ) -> Self {
        Self {
            trading_date,
            start_unix_nanoseconds,
            end_unix_nanoseconds,
        }
    }
    /// Returns the local date on which this session starts (its trading-date label).
    pub const fn trading_date(self) -> TradingDate {
        self.trading_date
    }

    /// Returns the inclusive session start instant as Unix nanoseconds.
    pub const fn start_unix_nanoseconds(self) -> i128 {
        self.start_unix_nanoseconds
    }
    /// Returns the exclusive session end instant as Unix nanoseconds.
    pub const fn end_unix_nanoseconds(self) -> i128 {
        self.end_unix_nanoseconds
    }
    /// Returns the elapsed session length in nanoseconds.
    pub const fn duration_nanoseconds(self) -> i128 {
        self.end_unix_nanoseconds - self.start_unix_nanoseconds
    }
}

/// Error returned when a session template has invalid local boundary ordering.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum SessionTemplateError {
    /// Same-day sessions must end later; next-day sessions must end no later than start.
    #[error("session boundaries do not match the selected end-day policy")]
    InvalidBoundaryOrder,
}

/// Error returned when a recurring session cannot be resolved for a concrete date.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum SessionResolutionError {
    /// The supplied Gregorian date is invalid or outside the supported range.
    #[error("session date is not a valid supported Gregorian date")]
    InvalidDate,
    /// The session's next local calendar date cannot be represented.
    #[error("session end date is outside the supported calendar range")]
    DateOutOfRange,
    /// A validated market timestamp could not be represented by the timezone engine.
    #[error("market timestamp cannot be represented in the calendar timezone")]
    InvalidTimestamp,
    /// The configured timezone is unavailable in the active timezone database.
    #[error("session timezone is unavailable")]
    TimezoneUnavailable,
    /// A local boundary is ambiguous and the configured policy rejected it, or cannot be represented.
    #[error("session boundary cannot be resolved under the configured DST policy")]
    UnresolvableBoundary,
    /// Resolved UTC end is not later than resolved UTC start.
    #[error("resolved session must have a positive elapsed duration")]
    NonPositiveResolvedSession,
}

mod calendar;
mod date_override;
mod period;
mod period_sessions;
pub use calendar::{MarketCalendar, MarketCalendarError, MarketCalendarResolutionError};
pub use date_override::{
    MarketDateOverride, MarketDateOverrideError, OverrideSession, OverrideSessionError,
    TradingDate, TradingDateError,
};

pub use period::{TradingDateIter, TradingPeriod, TradingPeriodError};
pub use period_sessions::MarketSessionIter;
