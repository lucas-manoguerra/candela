use std::str::FromStr;

use candela_domain::{instrument::TradingStatus, market_data::MarketTimestamp};
use serde_json::Value;
use thiserror::Error;

/// Errors returned while parsing BingX USDⓢ-M public metadata.
#[derive(Debug, Error)]
pub enum BingxUsdmParseError {
    /// The response JSON is malformed.
    #[error("invalid BingX USDⓢ-M JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is absent or has an unsupported JSON type.
    #[error("missing or invalid BingX USDⓢ-M field `{0}`")]
    MissingField(&'static str),
    /// BingX returned a non-success API response.
    #[error("BingX API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// A provider contract ID occurs more than once.
    #[error("BingX USDⓢ-M response contains duplicate contract ID `{0}`")]
    DuplicateContractId(String),
    /// A provider symbol occurs more than once.
    #[error("BingX USDⓢ-M response contains duplicate symbol `{0}`")]
    DuplicateSymbol(String),
    /// A provider value cannot be represented by its corresponding domain type.
    #[error("invalid BingX USDⓢ-M field `{field}` value `{value}`")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original value rejected by the parser.
        value: String,
    },
}

pub(super) fn response_code(value: &Value) -> Result<String, BingxUsdmParseError> {
    match value.get("code") {
        Some(Value::String(raw)) => Ok(raw.clone()),
        Some(Value::Number(raw)) => Ok(raw.to_string()),
        _ => Err(BingxUsdmParseError::MissingField("code")),
    }
}

pub(super) fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BingxUsdmParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BingxUsdmParseError::MissingField(field))
}

pub(super) fn integer_field(
    value: &Value,
    field: &'static str,
) -> Result<i64, BingxUsdmParseError> {
    match value.get(field) {
        Some(Value::Number(raw)) => raw.as_i64().ok_or(BingxUsdmParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map_err(|_| invalid(field, raw)),
        _ => Err(BingxUsdmParseError::MissingField(field)),
    }
}

pub(super) fn decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, BingxUsdmParseError> {
    let raw = decimal_text(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

pub(super) fn optional_decimal_text(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BingxUsdmParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        _ => decimal_text(value, field).map(Some),
    }
}

fn decimal_text(value: &Value, field: &'static str) -> Result<String, BingxUsdmParseError> {
    let raw = match value.get(field) {
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(raw)) => raw.clone(),
        _ => return Err(BingxUsdmParseError::MissingField(field)),
    };
    expand_scientific_decimal(&raw).map_err(|()| invalid(field, &raw))
}

fn expand_scientific_decimal(raw: &str) -> Result<String, ()> {
    let Some((mantissa, exponent)) = raw.split_once(['e', 'E']) else {
        return Ok(raw.to_owned());
    };
    let exponent = exponent.parse::<i32>().map_err(|_| ())?;
    if !(-64..=64).contains(&exponent) {
        return Err(());
    }
    let (sign, unsigned) = match mantissa.strip_prefix('-') {
        Some(value) => ("-", value),
        None => ("", mantissa.strip_prefix('+').unwrap_or(mantissa)),
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = format!("{whole}{fraction}");
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(());
    }
    let position = i32::try_from(whole.len())
        .map_err(|_| ())?
        .checked_add(exponent)
        .ok_or(())?;
    let expanded = if position <= 0 {
        format!("0.{}{digits}", "0".repeat((-position) as usize))
    } else if position as usize >= digits.len() {
        format!("{digits}{}", "0".repeat(position as usize - digits.len()))
    } else {
        let index = position as usize;
        format!("{}.{}", &digits[..index], &digits[index..])
    };
    Ok(format!("{sign}{expanded}"))
}

pub(super) fn optional_bool_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<bool>, BingxUsdmParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(raw)) => Ok(Some(*raw)),
        Some(Value::String(raw)) if raw == "true" => Ok(Some(true)),
        Some(Value::String(raw)) if raw == "false" => Ok(Some(false)),
        _ => Err(BingxUsdmParseError::MissingField(field)),
    }
}

pub(super) fn optional_timestamp(
    value: &Value,
    field: &'static str,
) -> Result<Option<u64>, BingxUsdmParseError> {
    let Some(raw) = value.get(field) else {
        return Ok(None);
    };
    if raw.is_null() {
        return Ok(None);
    }
    let milliseconds = match raw {
        Value::Number(number) => number
            .as_i64()
            .ok_or(BingxUsdmParseError::MissingField(field))?,
        Value::String(text) => text.parse().map_err(|_| invalid(field, text))?,
        _ => return Err(BingxUsdmParseError::MissingField(field)),
    };
    if milliseconds < 0 {
        return Err(invalid(field, milliseconds));
    }
    if milliseconds == 0 {
        return Ok(None);
    }
    MarketTimestamp::from_unix_nanoseconds(i128::from(milliseconds) * 1_000_000)
        .map_err(|_| invalid(field, milliseconds))?;
    Ok(Some(milliseconds as u64))
}

pub(super) fn normalize_status(status: i64) -> TradingStatus {
    match status {
        1 => TradingStatus::Trading,
        0 => TradingStatus::Suspended,
        _ => TradingStatus::Unknown,
    }
}

pub(super) fn invalid(field: &'static str, value: impl ToString) -> BingxUsdmParseError {
    BingxUsdmParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
