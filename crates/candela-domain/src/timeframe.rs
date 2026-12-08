//! Time-based aggregation intervals for market data.
//!
//! Fixed intervals represent elapsed time. Calendar intervals represent calendar
//! units and must not be converted to fixed durations without market-calendar
//! and timezone context.

use std::{num::NonZeroU32, time::Duration};

use thiserror::Error;

/// A time-based aggregation interval.
///
/// No total ordering is provided because calendar and elapsed intervals cannot
/// be compared without a concrete calendar and session context.
///
/// Tick-, volume-, range-, and price-based bar construction are intentionally
/// outside this type because they are not temporal intervals.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Timeframe {
    /// An elapsed-time interval such as one minute or four hours.
    Fixed(FixedInterval),
    /// A calendar interval such as one day, one week, or one month.
    Calendar(CalendarInterval),
}

impl Timeframe {
    /// Creates a timeframe from a positive elapsed duration.
    pub fn fixed(duration: Duration) -> Result<Self, TimeframeError> {
        FixedInterval::new(duration).map(Self::Fixed)
    }

    /// Creates a timeframe from a positive calendar-unit multiplier.
    pub fn calendar(count: u32, unit: CalendarUnit) -> Result<Self, TimeframeError> {
        CalendarInterval::new(count, unit).map(Self::Calendar)
    }

    /// Returns the fixed interval when this timeframe is duration-based.
    pub const fn as_fixed(self) -> Option<FixedInterval> {
        match self {
            Self::Fixed(interval) => Some(interval),
            Self::Calendar(_) => None,
        }
    }

    /// Returns the calendar interval when this timeframe is calendar-based.
    pub const fn as_calendar(self) -> Option<CalendarInterval> {
        match self {
            Self::Fixed(_) => None,
            Self::Calendar(interval) => Some(interval),
        }
    }
}

/// A positive elapsed-time interval with nanosecond-capable precision.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FixedInterval(Duration);

impl FixedInterval {
    /// Creates an interval, rejecting a zero duration.
    pub fn new(duration: Duration) -> Result<Self, TimeframeError> {
        if duration.is_zero() {
            return Err(TimeframeError::ZeroFixedDuration);
        }

        Ok(Self(duration))
    }

    /// Returns the exact elapsed duration.
    pub const fn duration(self) -> Duration {
        self.0
    }
}

/// A positive multiple of a calendar unit.
///
/// Calendar intervals are not ordered by an assumed elapsed duration.
///
/// Calendar boundaries are resolved by a separate calendar/session policy;
/// this value does not imply a timezone or an exchange trading schedule.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CalendarInterval {
    count: NonZeroU32,
    unit: CalendarUnit,
}

impl CalendarInterval {
    /// Creates a calendar interval, rejecting a zero multiplier.
    pub fn new(count: u32, unit: CalendarUnit) -> Result<Self, TimeframeError> {
        let count = NonZeroU32::new(count).ok_or(TimeframeError::ZeroCalendarCount)?;
        Ok(Self { count, unit })
    }

    /// Returns the positive calendar-unit multiplier.
    pub const fn count(self) -> u32 {
        self.count.get()
    }

    /// Returns the calendar unit without converting it to elapsed time.
    pub const fn unit(self) -> CalendarUnit {
        self.unit
    }
}

/// Calendar unit used by a calendar-based timeframe.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CalendarUnit {
    /// A calendar day, not necessarily a full 24-hour trading session.
    Day,
    /// A calendar week, whose boundary is defined by the market calendar.
    Week,
    /// A calendar month of variable length.
    Month,
    /// A calendar quarter of three calendar months.
    Quarter,
    /// A calendar year of variable length.
    Year,
}

/// Error returned when a timeframe interval violates its construction rules.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum TimeframeError {
    /// A fixed interval must have a non-zero duration.
    #[error("fixed timeframe duration must be greater than zero")]
    ZeroFixedDuration,
    /// A calendar interval must have a non-zero multiplier.
    #[error("calendar timeframe multiplier must be greater than zero")]
    ZeroCalendarCount,
}
