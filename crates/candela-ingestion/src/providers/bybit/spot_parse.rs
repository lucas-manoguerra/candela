//! JSON field parsing helpers shared by the Bybit Spot normalizer.

use super::BybitSpotParseError;
use serde_json::Value;
use std::str::FromStr;

pub(super) fn object_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a Value, BybitSpotParseError> {
    value
        .get(field)
        .filter(|item| item.is_object())
        .ok_or(BybitSpotParseError::MissingField(field))
}

pub(super) fn optional_object<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<Option<&'a Value>, BybitSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(_)) => Ok(value.get(field)),
        _ => Err(BybitSpotParseError::MissingField(field)),
    }
}

pub(super) fn required_string<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BybitSpotParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|raw| !raw.is_empty())
        .ok_or(BybitSpotParseError::MissingField(field))
}

pub(super) fn optional_string(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BybitSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        _ => Err(BybitSpotParseError::MissingField(field)),
    }
}

pub(super) fn scalar_text(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BybitSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        Some(Value::Number(raw)) => Ok(Some(raw.to_string())),
        _ => Err(BybitSpotParseError::MissingField(field)),
    }
}

pub(super) fn optional_scalar_text(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BybitSpotParseError> {
    scalar_text(value, field)
}

pub(super) fn required_u64(value: &Value, field: &'static str) -> Result<u64, BybitSpotParseError> {
    match value.get(field) {
        Some(Value::Number(raw)) => raw.as_u64().ok_or(BybitSpotParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map_err(|_| invalid(field, raw)),
        _ => Err(BybitSpotParseError::MissingField(field)),
    }
}

pub(super) fn decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, BybitSpotParseError> {
    optional_decimal(value, field)?.ok_or(BybitSpotParseError::MissingField(field))
}

pub(super) fn optional_decimal<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<T>, BybitSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => raw.parse().map(Some).map_err(|_| invalid(field, raw)),
        Some(Value::Number(raw)) => raw
            .to_string()
            .parse()
            .map(Some)
            .map_err(|_| invalid(field, raw)),
        _ => Err(BybitSpotParseError::MissingField(field)),
    }
}

pub(super) fn optional_decimal_text<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BybitSpotParseError> {
    let Some(raw) = scalar_text(value, field)? else {
        return Ok(None);
    };
    raw.parse::<T>().map_err(|_| invalid(field, &raw))?;
    Ok(Some(raw))
}

pub(super) fn invalid(field: &'static str, value: impl ToString) -> BybitSpotParseError {
    BybitSpotParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
