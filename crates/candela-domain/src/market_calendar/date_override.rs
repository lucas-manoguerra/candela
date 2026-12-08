//! Date-specific market calendar overrides.

use jiff::civil::Date;

use thiserror::Error;

use super::{DstDisambiguation, LocalTime, SessionEndDay};

/// A validated Gregorian calendar date used by market-calendar rules.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TradingDate {
    year: i32,
    month: u8,
    day: u8,
}

impl TradingDate {
    /// Creates a date after validating its Gregorian year, month, and day.
    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, TradingDateError> {
        let year = i16::try_from(year).map_err(|_| TradingDateError)?;
        Date::new(year, month as i8, day as i8).map_err(|_| TradingDateError)?;
        Ok(Self {
            year: i32::from(year),
            month,
            day,
        })
    }

    pub(super) fn to_civil(self) -> Date {
        Date::new(self.year as i16, self.month as i8, self.day as i8)
            .expect("TradingDate is validated at construction")
    }

    pub(super) fn from_civil(date: Date) -> Result<Self, TradingDateError> {
        Self::new(
            i32::from(date.year()),
            u8::try_from(date.month()).map_err(|_| TradingDateError)?,
            u8::try_from(date.day()).map_err(|_| TradingDateError)?,
        )
    }
    /// Returns the Gregorian year.
    pub const fn year(self) -> i32 {
        self.year
    }

    /// Returns the Gregorian month, in the range `1..=12`.
    pub const fn month(self) -> u8 {
        self.month
    }

    /// Returns the day of the month.
    pub const fn day(self) -> u8 {
        self.day
    }
}

/// Error returned when a Gregorian trading date is invalid or unsupported.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("trading date is not a valid supported Gregorian date")]
pub struct TradingDateError;

/// A one-off local session window used by a date-specific calendar override.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OverrideSession {
    start: LocalTime,
    end: LocalTime,
    end_day: SessionEndDay,
    dst_disambiguation: DstDisambiguation,
}

impl OverrideSession {
    /// Creates a one-off session window and validates its local boundary ordering.
    pub fn new(
        start: LocalTime,
        end: LocalTime,
        end_day: SessionEndDay,
        dst_disambiguation: DstDisambiguation,
    ) -> Result<Self, OverrideSessionError> {
        let valid = match end_day {
            SessionEndDay::SameDay => end > start,
            SessionEndDay::NextDay => end <= start,
        };
        if !valid {
            return Err(OverrideSessionError);
        }
        Ok(Self {
            start,
            end,
            end_day,
            dst_disambiguation,
        })
    }

    /// Returns the local start boundary.
    pub const fn start(self) -> LocalTime {
        self.start
    }

    /// Returns the local end boundary.
    pub const fn end(self) -> LocalTime {
        self.end
    }

    /// Returns whether the end occurs on the same or following local date.
    pub const fn end_day(self) -> SessionEndDay {
        self.end_day
    }

    /// Returns the explicit daylight-saving disambiguation policy.
    pub const fn dst_disambiguation(self) -> DstDisambiguation {
        self.dst_disambiguation
    }
}

/// Error returned when a one-off session has invalid local boundary ordering.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("override session boundaries do not match the selected end-day policy")]
pub struct OverrideSessionError;

/// Replaces the recurring schedule for one local trading date.
///
/// An empty session list means the date is closed. A non-empty list replaces
/// recurring sessions whose local start date is this date. It does not cancel
/// an overnight session that started on the preceding date.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDateOverride {
    date: TradingDate,
    sessions: Vec<OverrideSession>,
}

impl MarketDateOverride {
    /// Creates a full-day closure for the supplied date.
    pub const fn closed(date: TradingDate) -> Self {
        Self {
            date,
            sessions: Vec::new(),
        }
    }

    /// Creates a replacement schedule; the iterator must contain at least one session.
    pub fn replace_sessions(
        date: TradingDate,
        sessions: impl IntoIterator<Item = OverrideSession>,
    ) -> Result<Self, MarketDateOverrideError> {
        let sessions: Vec<_> = sessions.into_iter().collect();
        if sessions.is_empty() {
            return Err(MarketDateOverrideError::EmptyReplacement);
        }
        if has_overlap(&sessions) {
            return Err(MarketDateOverrideError::OverlappingSessions);
        }
        Ok(Self { date, sessions })
    }

    /// Returns the date replaced by this rule.
    pub const fn date(&self) -> TradingDate {
        self.date
    }

    /// Returns the replacement sessions; an empty slice represents a closure.
    pub fn sessions(&self) -> &[OverrideSession] {
        &self.sessions
    }
}

/// Error returned when a date-specific replacement schedule is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum MarketDateOverrideError {
    /// Replacement schedules must contain at least one session; use `closed` for closures.
    #[error("a replacement schedule must contain at least one session")]
    EmptyReplacement,
    /// Local session windows in a replacement schedule must not overlap.
    #[error("date-specific replacement sessions must not overlap")]
    OverlappingSessions,
}

fn has_overlap(sessions: &[OverrideSession]) -> bool {
    let mut windows: Vec<_> = sessions
        .iter()
        .map(|session| {
            let start = seconds(session.start);
            let end = seconds(session.end)
                + match session.end_day {
                    SessionEndDay::SameDay => 0,
                    SessionEndDay::NextDay => 86_400,
                };
            (start, end)
        })
        .collect();
    windows.sort_unstable_by_key(|window| window.0);
    windows.windows(2).any(|pair| pair[0].1 > pair[1].0)
}

fn seconds(time: LocalTime) -> u32 {
    u32::from(time.hour()) * 3_600 + u32::from(time.minute()) * 60 + u32::from(time.second())
}
