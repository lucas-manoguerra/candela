use std::cmp::Ordering;

use crate::market_calendar::TradingDate;

use super::MarketTimestamp;

/// Horizontal time coordinate for a market bar.
///
/// Absolute UTC instants and date-only trading values are separate domains.
/// A trading date is never implicitly converted to midnight in a timezone.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BarTime {
    /// An absolute timestamp on the UTC timeline.
    UtcTimestamp(MarketTimestamp),
    /// A Gregorian trading date without an implied time or timezone.
    TradingDate(TradingDate),
}

impl BarTime {
    /// Returns the coordinate domain used by this value.
    pub const fn domain(self) -> BarTimeDomain {
        match self {
            Self::UtcTimestamp(_) => BarTimeDomain::UtcTimestamp,
            Self::TradingDate(_) => BarTimeDomain::TradingDate,
        }
    }

    /// Compares coordinates only when both values use the same domain.
    pub fn cmp_same_domain(self, other: Self) -> Option<Ordering> {
        match (self, other) {
            (Self::UtcTimestamp(left), Self::UtcTimestamp(right)) => Some(left.cmp(&right)),
            (Self::TradingDate(left), Self::TradingDate(right)) => Some(left.cmp(&right)),
            _ => None,
        }
    }
}

/// A market-bar coordinate domain.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BarTimeDomain {
    /// Absolute UTC instants with nanosecond precision.
    UtcTimestamp,
    /// Gregorian trading dates without timezone conversion.
    TradingDate,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_only_coordinates_from_the_same_domain() {
        let first = BarTime::UtcTimestamp(MarketTimestamp::from_unix_nanoseconds(1).unwrap());
        let second = BarTime::UtcTimestamp(MarketTimestamp::from_unix_nanoseconds(2).unwrap());
        let date = BarTime::TradingDate(TradingDate::new(2024, 1, 1).unwrap());

        assert_eq!(first.domain(), BarTimeDomain::UtcTimestamp);
        assert_eq!(date.domain(), BarTimeDomain::TradingDate);
        assert_eq!(first.cmp_same_domain(second), Some(Ordering::Less));
        assert_eq!(first.cmp_same_domain(date), None);
    }

    #[test]
    fn compares_trading_dates_without_assigning_a_timezone() {
        let first = BarTime::TradingDate(TradingDate::new(2024, 1, 1).unwrap());
        let second = BarTime::TradingDate(TradingDate::new(2024, 1, 2).unwrap());

        assert_eq!(first.cmp_same_domain(second), Some(Ordering::Less));
    }
}
