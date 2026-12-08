//! Lazy resolution of market sessions across a calendar-aligned period.

use std::iter::FusedIterator;

use super::{
    MarketCalendar, MarketCalendarResolutionError, ResolvedSession, TradingDate, TradingDateIter,
    TradingPeriod,
};

/// Lazily resolves sessions whose local start dates belong to a trading period.
///
/// Each date is resolved only when iteration reaches it. At most the sessions for
/// one date are buffered at a time. A resolution error is yielded once and then
/// terminates the iterator.
pub struct MarketSessionIter<'a> {
    calendar: &'a MarketCalendar,
    dates: TradingDateIter,
    sessions: std::vec::IntoIter<ResolvedSession>,
    failed: bool,
}

impl<'a> MarketSessionIter<'a> {
    pub(super) fn new(calendar: &'a MarketCalendar, period: TradingPeriod) -> Self {
        Self {
            calendar,
            dates: period.dates(),
            sessions: Vec::new().into_iter(),
            failed: false,
        }
    }
}

impl Iterator for MarketSessionIter<'_> {
    type Item = Result<ResolvedSession, MarketCalendarResolutionError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }

        loop {
            if let Some(session) = self.sessions.next() {
                return Some(Ok(session));
            }

            let date: TradingDate = self.dates.next()?;
            self.sessions = Vec::new().into_iter();
            match self.calendar.resolve_on(
                date.year(),
                u32::from(date.month()),
                u32::from(date.day()),
            ) {
                Ok(sessions) => self.sessions = sessions.into_iter(),
                Err(error) => {
                    self.failed = true;
                    return Some(Err(error));
                }
            }
        }
    }
}

impl FusedIterator for MarketSessionIter<'_> {}
