//! Calendar-aligned trading periods derived from a market calendar.

use std::iter::FusedIterator;

use jiff::{
    ToSpan, Unit,
    civil::{Date, Weekday as JiffWeekday},
};
use thiserror::Error;

use super::TradingDate;
use crate::timeframe::{CalendarInterval, CalendarUnit};

/// A half-open range of local trading dates containing a requested date.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TradingPeriod {
    start: TradingDate,
    end_exclusive: TradingDate,
}

/// A lazy iterator over the local dates in a [`TradingPeriod`].
#[derive(Clone, Debug)]
pub struct TradingDateIter {
    next: Option<Date>,
    end_exclusive: Date,
}

impl Iterator for TradingDateIter {
    type Item = TradingDate;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.next?;
        if current >= self.end_exclusive {
            self.next = None;
            return None;
        }
        self.next = current.tomorrow().ok();
        Some(TradingDate::from_civil(current))
    }
}

impl FusedIterator for TradingDateIter {}
impl TradingPeriod {
    /// Iterates over every local date in this period without allocating a date list.
    pub fn dates(self) -> TradingDateIter {
        TradingDateIter {
            next: Some(self.start.to_civil()),
            end_exclusive: self.end_exclusive.to_civil(),
        }
    }
    /// Returns the first local date included in the period.
    pub const fn start_date(self) -> TradingDate {
        self.start
    }

    /// Returns the first local date excluded from the period.
    pub const fn end_date_exclusive(self) -> TradingDate {
        self.end_exclusive
    }
}

/// Error returned when a calendar timeframe period cannot be represented.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum TradingPeriodError {
    /// The period boundary falls outside the supported Gregorian date range.
    #[error("calendar timeframe period exceeds the supported Gregorian date range")]
    DateOutOfRange,
}

pub(super) fn containing_period(
    interval: CalendarInterval,
    trading_date: TradingDate,
) -> Result<TradingPeriod, TradingPeriodError> {
    let date = trading_date.to_civil();
    let count = i64::from(interval.count());
    let (start, end) = match interval.unit() {
        CalendarUnit::Day => day_period(date, count)?,
        CalendarUnit::Week => week_period(date, count)?,
        CalendarUnit::Month => month_period(date, count)?,
        CalendarUnit::Quarter => month_period(
            date,
            count
                .checked_mul(3)
                .ok_or(TradingPeriodError::DateOutOfRange)?,
        )?,
        CalendarUnit::Year => year_period(date, count)?,
    };
    Ok(TradingPeriod {
        start: TradingDate::from_civil(start),
        end_exclusive: TradingDate::from_civil(end),
    })
}

fn day_period(date: Date, count: i64) -> Result<(Date, Date), TradingPeriodError> {
    let epoch = Date::new(1970, 1, 1).expect("Unix epoch is a valid civil date");
    let elapsed = i64::from(
        date.since((Unit::Day, epoch))
            .map_err(|_| TradingPeriodError::DateOutOfRange)?
            .get_days(),
    );
    let offset = elapsed
        .div_euclid(count)
        .checked_mul(count)
        .ok_or(TradingPeriodError::DateOutOfRange)?;
    let start = add_days(epoch, offset)?;
    let end = add_days(start, count)?;
    Ok((start, end))
}

fn week_period(date: Date, count: i64) -> Result<(Date, Date), TradingPeriodError> {
    let monday = date
        .checked_add((-weekday_offset(date.weekday())).days())
        .map_err(|_| TradingPeriodError::DateOutOfRange)?;
    let epoch_monday = Date::new(1970, 1, 5).expect("1970-01-05 is a valid Monday");
    let elapsed_days = i64::from(
        monday
            .since((Unit::Day, epoch_monday))
            .map_err(|_| TradingPeriodError::DateOutOfRange)?
            .get_days(),
    );
    let elapsed_weeks = elapsed_days.div_euclid(7);
    let start_week = elapsed_weeks
        .div_euclid(count)
        .checked_mul(count)
        .ok_or(TradingPeriodError::DateOutOfRange)?;
    let start = add_days(
        epoch_monday,
        start_week
            .checked_mul(7)
            .ok_or(TradingPeriodError::DateOutOfRange)?,
    )?;
    let end = add_days(
        start,
        count
            .checked_mul(7)
            .ok_or(TradingPeriodError::DateOutOfRange)?,
    )?;
    Ok((start, end))
}

fn month_period(date: Date, count: i64) -> Result<(Date, Date), TradingPeriodError> {
    let index = i64::from(date.year()) * 12 + i64::from(date.month() - 1);
    let anchor = 1970_i64 * 12;
    let start_index = anchor + (index - anchor).div_euclid(count) * count;
    let end_index = start_index
        .checked_add(count)
        .ok_or(TradingPeriodError::DateOutOfRange)?;
    Ok((date_at_month(start_index)?, date_at_month(end_index)?))
}

fn year_period(date: Date, count: i64) -> Result<(Date, Date), TradingPeriodError> {
    let year = i64::from(date.year());
    let start_year = 1970 + (year - 1970).div_euclid(count) * count;
    let end_year = start_year
        .checked_add(count)
        .ok_or(TradingPeriodError::DateOutOfRange)?;
    Ok((
        date_at_month(start_year * 12)?,
        date_at_month(end_year * 12)?,
    ))
}

fn date_at_month(index: i64) -> Result<Date, TradingPeriodError> {
    let year = index.div_euclid(12);
    let month = index.rem_euclid(12) + 1;
    Date::new(
        i16::try_from(year).map_err(|_| TradingPeriodError::DateOutOfRange)?,
        i8::try_from(month).map_err(|_| TradingPeriodError::DateOutOfRange)?,
        1,
    )
    .map_err(|_| TradingPeriodError::DateOutOfRange)
}

fn add_days(date: Date, days: i64) -> Result<Date, TradingPeriodError> {
    let days = i32::try_from(days).map_err(|_| TradingPeriodError::DateOutOfRange)?;
    date.checked_add(days.days())
        .map_err(|_| TradingPeriodError::DateOutOfRange)
}

fn weekday_offset(day: JiffWeekday) -> i64 {
    match day {
        JiffWeekday::Monday => 0,
        JiffWeekday::Tuesday => 1,
        JiffWeekday::Wednesday => 2,
        JiffWeekday::Thursday => 3,
        JiffWeekday::Friday => 4,
        JiffWeekday::Saturday => 5,
        JiffWeekday::Sunday => 6,
    }
}
