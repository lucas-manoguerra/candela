use thiserror::Error;

use super::Price;

/// Validated open-high-low-close prices.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ohlc {
    open: Price,
    high: Price,
    low: Price,
    close: Price,
}

impl Ohlc {
    /// Creates OHLC values after validating their price relationships.
    pub fn new(open: Price, high: Price, low: Price, close: Price) -> Result<Self, OhlcError> {
        if high < low || high < open || high < close || low > open || low > close {
            return Err(OhlcError::InvalidPriceOrdering);
        }
        Ok(Self {
            open,
            high,
            low,
            close,
        })
    }

    /// Returns the opening price.
    pub const fn open(self) -> Price {
        self.open
    }
    /// Returns the highest price.
    pub const fn high(self) -> Price {
        self.high
    }
    /// Returns the lowest price.
    pub const fn low(self) -> Price {
        self.low
    }
    /// Returns the closing price.
    pub const fn close(self) -> Price {
        self.close
    }
}

/// Error returned when OHLC price relationships are invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum OhlcError {
    /// High must be at least open, close, and low; low must be at most open and close.
    #[error("OHLC prices violate high/low ordering invariants")]
    InvalidPriceOrdering,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn price(value: &str) -> Price {
        value.parse().unwrap()
    }

    #[test]
    fn accepts_valid_ohlc_prices_including_negative_values() {
        let values = Ohlc::new(price("-10"), price("-5"), price("-12"), price("-8")).unwrap();
        assert_eq!(values.open().to_string(), "-10");
        assert_eq!(values.high().to_string(), "-5");
        assert_eq!(values.low().to_string(), "-12");
        assert_eq!(values.close().to_string(), "-8");
    }

    #[test]
    fn rejects_inconsistent_high_and_low_values() {
        assert_eq!(
            Ohlc::new(price("10"), price("9"), price("8"), price("11")),
            Err(OhlcError::InvalidPriceOrdering),
        );
        assert_eq!(
            Ohlc::new(price("10"), price("12"), price("11"), price("9")),
            Err(OhlcError::InvalidPriceOrdering),
        );
    }
}
