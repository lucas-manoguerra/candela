use std::str::FromStr;

use rust_decimal::Decimal;
use thiserror::Error;

/// Error returned when a decimal value cannot be represented.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("decimal value is invalid or exceeds the supported precision and range")]
pub struct DecimalValueError;

/// Parses plain decimal notation without allowing the backend to reduce input scale.
pub(super) fn parse_decimal(value: &str) -> Result<Decimal, DecimalValueError> {
    let bytes = value.as_bytes();
    let digits = if matches!(bytes.first(), Some(b'+' | b'-')) {
        &bytes[1..]
    } else {
        bytes
    };
    if digits.is_empty() {
        return Err(DecimalValueError);
    }

    let mut decimal_point_seen = false;
    let mut integer_digits = 0_usize;
    let mut fractional_digits = 0_usize;
    for byte in digits {
        match byte {
            b'0'..=b'9' if decimal_point_seen => fractional_digits += 1,
            b'0'..=b'9' => integer_digits += 1,
            b'.' if !decimal_point_seen => decimal_point_seen = true,
            _ => return Err(DecimalValueError),
        }
    }

    if integer_digits == 0 || fractional_digits > 28 {
        return Err(DecimalValueError);
    }

    Decimal::from_str(value).map_err(|_| DecimalValueError)
}
