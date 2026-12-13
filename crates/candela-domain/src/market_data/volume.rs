use std::{fmt, str::FromStr};

use rust_decimal::{Decimal, prelude::ToPrimitive};
use thiserror::Error;

use super::decimal_value::parse_decimal;

/// A non-negative exact decimal traded volume or quantity.
///
/// `FromStr` accepts plain base-10 decimal notation with at most 28 fractional digits.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Volume(Decimal);

impl Volume {
    /// Returns zero volume.
    pub const fn zero() -> Self {
        Self(Decimal::ZERO)
    }

    /// Creates a volume from a non-negative integer coefficient and decimal scale.
    /// The supported decimal scale is at most 28.
    pub fn from_scaled(coefficient: i128, scale: u32) -> Result<Self, VolumeError> {
        let value = Decimal::try_from_i128_with_scale(coefficient, scale)
            .map_err(|_| VolumeError::InvalidRepresentation)?;
        Self::try_from_decimal(value)
    }

    /// Adds two volumes, returning `None` if the decimal range is exceeded.
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    /// Returns whether this volume is exactly zero.
    pub fn is_zero(self) -> bool {
        self.0.is_zero()
    }

    /// Converts the exact decimal volume to binary floating point for presentation.
    ///
    /// This conversion can lose decimal precision. Never use its result for financial
    /// calculations, persistence, or comparisons.
    pub fn to_f64_lossy(self) -> f64 {
        self.0
            .to_f64()
            .expect("every supported Decimal is within the finite f64 exponent range")
    }

    fn try_from_decimal(value: Decimal) -> Result<Self, VolumeError> {
        if value < Decimal::ZERO {
            return Err(VolumeError::Negative);
        }
        Ok(Self(value))
    }
}

impl FromStr for Volume {
    type Err = VolumeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let decimal = parse_decimal(value).map_err(|_| VolumeError::InvalidRepresentation)?;
        Self::try_from_decimal(decimal)
    }
}

impl fmt::Display for Volume {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Error returned when a volume is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum VolumeError {
    /// The decimal text, coefficient, or scale is not representable.
    #[error("volume decimal representation is invalid or out of range")]
    InvalidRepresentation,
    /// Volume cannot be negative.
    #[error("volume cannot be negative")]
    Negative,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_zero_and_positive_decimal_volume() {
        assert!(Volume::zero().is_zero());
        assert!("-0.00".parse::<Volume>().unwrap().is_zero());
        let volume: Volume = "123456.00000001".parse().unwrap();
        assert_eq!(volume.to_string(), "123456.00000001");
    }

    #[test]
    fn rejects_negative_and_invalid_volume() {
        assert_eq!("-0.01".parse::<Volume>(), Err(VolumeError::Negative));
        assert_eq!(
            "invalid".parse::<Volume>(),
            Err(VolumeError::InvalidRepresentation)
        );
        assert!("0.00000000000000000000000000001".parse::<Volume>().is_err());
        assert!("79228162514264337593543950336".parse::<Volume>().is_err());
    }

    #[test]
    fn checked_add_reports_decimal_overflow() {
        let maximum = Volume::from_scaled(79_228_162_514_264_337_593_543_950_335, 0).unwrap();
        let one = Volume::from_scaled(1, 0).unwrap();
        assert!(maximum.checked_add(one).is_none());
        assert_eq!(one.checked_add(one).unwrap().to_string(), "2");
    }
}
