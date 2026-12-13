use std::{fmt, str::FromStr};

use rust_decimal::Decimal;
use thiserror::Error;

use super::decimal_value::parse_decimal;

/// A non-negative exact monetary amount denominated in a quote or settlement asset.
///
/// `FromStr` accepts plain base-10 decimal notation with at most 28 fractional digits.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Notional(Decimal);

impl Notional {
    /// Returns zero notional.
    pub const fn zero() -> Self {
        Self(Decimal::ZERO)
    }

    /// Creates a notional from a non-negative integer coefficient and decimal scale.
    pub fn from_scaled(coefficient: i128, scale: u32) -> Result<Self, NotionalError> {
        let value = Decimal::try_from_i128_with_scale(coefficient, scale)
            .map_err(|_| NotionalError::InvalidRepresentation)?;
        Self::try_from_decimal(value)
    }

    /// Returns whether this notional is exactly zero.
    pub fn is_zero(self) -> bool {
        self.0.is_zero()
    }

    fn try_from_decimal(value: Decimal) -> Result<Self, NotionalError> {
        if value < Decimal::ZERO {
            return Err(NotionalError::Negative);
        }
        Ok(Self(value))
    }
}

impl FromStr for Notional {
    type Err = NotionalError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let decimal = parse_decimal(value).map_err(|_| NotionalError::InvalidRepresentation)?;
        Self::try_from_decimal(decimal)
    }
}

impl fmt::Display for Notional {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Error returned when a notional is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum NotionalError {
    /// The decimal text, coefficient, or scale is not representable.
    #[error("notional decimal representation is invalid or out of range")]
    InvalidRepresentation,
    /// Notional cannot be negative.
    #[error("notional cannot be negative")]
    Negative,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_zero_and_positive_exact_notional() {
        assert!(Notional::zero().is_zero());
        let value: Notional = "123.45000001".parse().unwrap();
        assert_eq!(value.to_string(), "123.45000001");
    }

    #[test]
    fn rejects_negative_and_unrepresentable_notional() {
        assert_eq!("-0.01".parse::<Notional>(), Err(NotionalError::Negative));
        assert!(
            "0.00000000000000000000000000001"
                .parse::<Notional>()
                .is_err()
        );
        assert!(Notional::from_scaled(1, 29).is_err());
    }
}
