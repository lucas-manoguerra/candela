use std::{fmt, str::FromStr};

use jiff::Timestamp;
use thiserror::Error;

/// An absolute market-data instant on the UTC timeline.
///
/// Jiff validates and parses timestamps internally; its types are not exposed.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MarketTimestamp(Timestamp);

impl MarketTimestamp {
    /// Creates an instant from signed Unix nanoseconds.
    pub fn from_unix_nanoseconds(value: i128) -> Result<Self, MarketTimestampError> {
        Timestamp::from_nanosecond(value)
            .map(Self)
            .map_err(|_| MarketTimestampError)
    }

    /// Returns the exact signed Unix timestamp in nanoseconds.
    pub fn as_unix_nanoseconds(self) -> i128 {
        self.0.as_nanosecond()
    }
}

impl fmt::Display for MarketTimestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl FromStr for MarketTimestamp {
    type Err = MarketTimestampParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .parse::<Timestamp>()
            .map(Self)
            .map_err(|_| MarketTimestampParseError)
    }
}

/// Error returned when a Unix timestamp is outside Jiff's supported range.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("market timestamp is outside the supported UTC range")]
pub struct MarketTimestampError;

/// Error returned when timestamp text is invalid or lacks a UTC offset.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("market timestamp must be a valid timezone-qualified datetime")]
pub struct MarketTimestampParseError;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_exact_nanoseconds_and_pre_epoch_instants() {
        let timestamp = MarketTimestamp::from_unix_nanoseconds(1_735_689_600_123_456_789).unwrap();
        assert_eq!(timestamp.as_unix_nanoseconds(), 1_735_689_600_123_456_789);

        let before_epoch = MarketTimestamp::from_unix_nanoseconds(-1).unwrap();
        assert_eq!(before_epoch.as_unix_nanoseconds(), -1);
    }

    #[test]
    fn rejects_values_outside_supported_range() {
        assert!(MarketTimestamp::from_unix_nanoseconds(i128::MIN).is_err());
        assert!(MarketTimestamp::from_unix_nanoseconds(i128::MAX).is_err());
    }

    #[test]
    fn parses_offset_qualified_instants_and_normalizes_to_utc() {
        let timestamp: MarketTimestamp = "2024-06-19T15:22:45-04:00".parse().unwrap();
        assert_eq!(timestamp.to_string(), "2024-06-19T19:22:45Z");
        assert!("2024-06-19T15:22:45".parse::<MarketTimestamp>().is_err());
    }
}
