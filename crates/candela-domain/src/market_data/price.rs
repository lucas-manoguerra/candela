use std::{fmt, str::FromStr};

use rust_decimal::{Decimal, prelude::ToPrimitive};

use super::{DecimalValueError, decimal_value::parse_decimal};

/// An exact signed decimal price.
///
/// `FromStr` accepts plain base-10 decimal notation with at most 28 fractional digits.
///
/// Prices may be negative because some traded instruments can legitimately have
/// negative prices. The underlying decimal representation is private.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Price(Decimal);

impl Price {
    /// Creates a price from a signed integer coefficient and decimal scale.
    /// The supported decimal scale is at most 28.
    pub fn from_scaled(coefficient: i128, scale: u32) -> Result<Self, DecimalValueError> {
        Decimal::try_from_i128_with_scale(coefficient, scale)
            .map(Self)
            .map_err(|_| DecimalValueError)
    }

    /// Returns whether the price is strictly greater than zero.
    pub fn is_positive(self) -> bool {
        self.0 > Decimal::ZERO
    }

    /// Converts the exact decimal price to binary floating point for presentation.
    ///
    /// This conversion can lose decimal precision. Never use its result for financial
    /// calculations, persistence, or comparisons.
    pub fn to_f64_lossy(self) -> f64 {
        self.0
            .to_f64()
            .expect("every supported Decimal is within the finite f64 exponent range")
    }
}

impl FromStr for Price {
    type Err = DecimalValueError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        parse_decimal(value).map(Self)
    }
}

impl fmt::Display for Price {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_small_decimal_prices_exactly() {
        let price: Price = "0.0000000000000000000000000001".parse().unwrap();
        assert_eq!(price.to_string(), "0.0000000000000000000000000001");
    }

    #[test]
    fn supports_negative_prices() {
        let price: Price = "-37.63".parse().unwrap();
        assert_eq!(price.to_string(), "-37.63");
    }

    #[test]
    fn rejects_invalid_or_out_of_range_values() {
        assert!("not-a-price".parse::<Price>().is_err());
        assert!(Price::from_scaled(i128::MAX, u32::MAX).is_err());
        assert!(Price::from_scaled(1, 29).is_err());
        assert!("0.00000000000000000000000000001".parse::<Price>().is_err());
        assert!("79228162514264337593543950336".parse::<Price>().is_err());
    }

    #[test]
    fn makes_lossy_chart_conversion_explicit() {
        let price: Price = "0.1".parse().unwrap();
        assert_eq!(price.to_f64_lossy(), 0.1_f64);
    }
}
