//! Exact JSON field parsing helpers for Bybit Linear metadata.

use std::str::FromStr;

use candela_domain::market_data::MarketTimestamp;
use serde_json::Value;

use super::BybitLinearParseError;

pub(super) fn object_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a Value, BybitLinearParseError> {
    value
        .get(field)
        .filter(|item| item.is_object())
        .ok_or(BybitLinearParseError::MissingField(field))
}

pub(super) fn optional_object<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<Option<&'a Value>, BybitLinearParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(_)) => Ok(value.get(field)),
        _ => Err(BybitLinearParseError::MissingField(field)),
    }
}

pub(super) fn required_string<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BybitLinearParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|raw| !raw.is_empty())
        .ok_or(BybitLinearParseError::MissingField(field))
}

pub(super) fn optional_string(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BybitLinearParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        _ => Err(BybitLinearParseError::MissingField(field)),
    }
}

pub(super) fn scalar_text(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BybitLinearParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        Some(Value::Number(raw)) => Ok(Some(raw.to_string())),
        _ => Err(BybitLinearParseError::MissingField(field)),
    }
}

pub(super) fn optional_u64(
    value: &Value,
    field: &'static str,
) -> Result<Option<u64>, BybitLinearParseError> {
    let Some(raw) = scalar_text(value, field)? else {
        return Ok(None);
    };
    raw.parse().map(Some).map_err(|_| invalid(field, raw))
}

pub(super) fn optional_u32(
    value: &Value,
    field: &'static str,
) -> Result<Option<u32>, BybitLinearParseError> {
    let Some(raw) = scalar_text(value, field)? else {
        return Ok(None);
    };
    raw.parse().map(Some).map_err(|_| invalid(field, raw))
}

pub(super) fn optional_bool(
    value: &Value,
    field: &'static str,
) -> Result<Option<bool>, BybitLinearParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(raw)) => Ok(Some(*raw)),
        _ => Err(BybitLinearParseError::MissingField(field)),
    }
}

pub(super) fn decimal<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, BybitLinearParseError> {
    optional_decimal(value, field)?.ok_or(BybitLinearParseError::MissingField(field))
}

pub(super) fn optional_decimal<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<T>, BybitLinearParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if raw.is_empty() => Ok(None),
        Some(Value::String(raw)) => raw.parse().map(Some).map_err(|_| invalid(field, raw)),
        Some(Value::Number(raw)) => raw
            .to_string()
            .parse()
            .map(Some)
            .map_err(|_| invalid(field, raw)),
        _ => Err(BybitLinearParseError::MissingField(field)),
    }
}

pub(super) fn optional_decimal_text<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BybitLinearParseError> {
    let Some(raw) = scalar_text(value, field)? else {
        return Ok(None);
    };
    raw.parse::<T>().map_err(|_| invalid(field, &raw))?;
    Ok(Some(raw))
}

pub(super) fn string_array(
    value: &Value,
    field: &'static str,
) -> Result<Vec<String>, BybitLinearParseError> {
    let Some(values) = value.get(field) else {
        return Ok(Vec::new());
    };
    if values.is_null() {
        return Ok(Vec::new());
    }
    values
        .as_array()
        .ok_or(BybitLinearParseError::MissingField(field))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or(BybitLinearParseError::MissingField(field))
        })
        .collect()
}

pub(super) fn timestamp_text(
    field: &'static str,
    raw: &str,
) -> Result<MarketTimestamp, BybitLinearParseError> {
    let millis = raw.parse::<i128>().map_err(|_| invalid(field, raw))?;
    if millis <= 0 {
        return Err(invalid(field, raw));
    }
    let nanos = millis
        .checked_mul(1_000_000)
        .ok_or_else(|| invalid(field, raw))?;
    MarketTimestamp::from_unix_nanoseconds(nanos).map_err(|_| invalid(field, raw))
}

pub(super) fn optional_timestamp_text(
    field: &'static str,
    raw: &str,
) -> Result<Option<MarketTimestamp>, BybitLinearParseError> {
    if raw.is_empty() || raw == "0" {
        return Ok(None);
    }
    timestamp_text(field, raw).map(Some)
}

fn invalid(field: &'static str, value: impl ToString) -> BybitLinearParseError {
    BybitLinearParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
