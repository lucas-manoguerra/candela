//! Validation helpers and errors for OKX derivative metadata.

use std::str::FromStr;

use candela_domain::{
    instrument::TradingStatus,
    market::AssetCode,
    market_data::{MarketTimestamp, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Errors returned while parsing OKX derivative instrument metadata.
#[derive(Debug, Error)]
pub enum OkxDerivativeParseError {
    /// The response JSON is malformed.
    #[error("invalid OKX derivatives JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is absent or has the wrong JSON type.
    #[error("missing or invalid OKX field `{0}`")]
    MissingField(&'static str),
    /// OKX returned a non-success API response.
    #[error("OKX API error {code}: {message}")]
    ApiError {
        /// OKX API error code.
        code: String,
        /// Provider error message.
        message: String,
    },
    /// A dated FUTURES instrument must expose a valid expiry unless it is an X-Perp.
    #[error("OKX dated FUTURES instrument is missing a valid expTime")]
    MissingDatedExpiry,
    /// The response contains the same instrument more than once.
    #[error("duplicate OKX derivative instrument `{0}`")]
    DuplicateInstrument(String),
    /// A provider value cannot be represented or violates a domain invariant.
    #[error("invalid OKX field `{field}` value `{value}`")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original rejected provider value.
        value: String,
    },
}

pub(super) fn normalize_state(state: &str) -> TradingStatus {
    match state {
        "live" => TradingStatus::Trading,
        "preopen" => TradingStatus::PreLaunch,
        "suspend" | "rebase" | "post_only" | "test" | "settling" => TradingStatus::Suspended,
        "expired" => TradingStatus::Delisted,
        _ => TradingStatus::Unknown,
    }
}

pub(super) fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, OkxDerivativeParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(OkxDerivativeParseError::MissingField(field))
}

pub(super) fn asset_code(
    value: &Value,
    field: &'static str,
) -> Result<AssetCode, OkxDerivativeParseError> {
    let raw = string_field(value, field)?;
    AssetCode::new(raw).map_err(|_| invalid(field, raw))
}

pub(super) fn decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, OkxDerivativeParseError> {
    let raw = string_field(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

pub(super) fn optional_positive_decimal(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, OkxDerivativeParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if raw.is_empty() => Ok(None),
        Some(Value::String(raw)) => {
            let parsed = raw.parse::<Volume>().map_err(|_| invalid(field, raw))?;
            if parsed.is_zero() {
                Err(invalid(field, raw))
            } else {
                Ok(Some(raw.to_owned()))
            }
        }
        _ => Err(OkxDerivativeParseError::MissingField(field)),
    }
}

pub(super) fn optional_nonnegative_decimal(
    value: &Value,
    field: &'static str,
) -> Result<Option<Volume>, OkxDerivativeParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if raw.is_empty() => Ok(None),
        Some(Value::String(raw)) => {
            let parsed = raw.parse::<Volume>().map_err(|_| invalid(field, raw))?;
            if parsed.is_zero() {
                Ok(None)
            } else {
                Ok(Some(parsed))
            }
        }
        _ => Err(OkxDerivativeParseError::MissingField(field)),
    }
}

pub(super) fn optional_milliseconds_timestamp(
    value: &Value,
    field: &'static str,
) -> Result<Option<MarketTimestamp>, OkxDerivativeParseError> {
    let Some(raw) = value.get(field).and_then(Value::as_str) else {
        if value.get(field).is_none() || value.get(field) == Some(&Value::Null) {
            return Ok(None);
        }
        return Err(OkxDerivativeParseError::MissingField(field));
    };
    if raw.is_empty() || raw == "0" {
        return Ok(None);
    }
    let milliseconds = raw.parse::<i64>().map_err(|_| invalid(field, raw))?;
    if milliseconds <= 0 {
        return Err(invalid(field, raw));
    }
    MarketTimestamp::from_unix_nanoseconds(i128::from(milliseconds) * 1_000_000)
        .map(Some)
        .map_err(|_| invalid(field, raw))
}

pub(super) fn invalid(field: &'static str, value: impl ToString) -> OkxDerivativeParseError {
    OkxDerivativeParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}

pub(super) fn optional_bool(
    value: &Value,
    field: &'static str,
) -> Result<Option<bool>, OkxDerivativeParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(other) => Err(invalid(field, other)),
    }
}
