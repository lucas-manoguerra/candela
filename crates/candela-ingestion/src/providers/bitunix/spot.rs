//! Bitunix Spot trading-pair metadata normalization.
//!
//! The pair-list endpoint exposes an ID and the two asset tickers, but no
//! symbol field. The REST order examples use the concatenated BASEQUOTE form;
//! that request symbol is derived explicitly while the opaque pair ID is kept.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{Symbol, TradingStatus},
    market_data::{Price, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed Bitunix `GET /api/spot/v1/common/coin_pair/list` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BitunixSpotPairs {
    pairs: Vec<BitunixSpotPair>,
}

impl BitunixSpotPairs {
    /// Parses the public Spot pair-list response.
    pub fn parse(json: &str) -> Result<Self, BitunixSpotParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = response_code(&root)?;
        if code != "0" {
            return Err(BitunixSpotParseError::ApiError {
                code,
                message: string_field(&root, "msg").unwrap_or_default().to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(Value::as_array)
            .ok_or(BitunixSpotParseError::MissingField("data"))?;
        let mut ids = BTreeSet::new();
        let mut symbols = BTreeSet::new();
        let mut pairs = Vec::with_capacity(values.len());
        for value in values {
            let pair = BitunixSpotPair::parse(value)?;
            if let Some(id) = &pair.id
                && !ids.insert(id.clone())
            {
                return Err(BitunixSpotParseError::DuplicateId(id.clone()));
            }
            if !symbols.insert(pair.symbol.clone()) {
                return Err(BitunixSpotParseError::DuplicateSymbol(
                    pair.symbol.to_string(),
                ));
            }
            pairs.push(pair);
        }
        Ok(Self { pairs })
    }

    /// Returns pairs in provider response order.
    pub fn pairs(&self) -> &[BitunixSpotPair] {
        &self.pairs
    }
}

/// Normalized Bitunix Spot pair metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BitunixSpotPair {
    id: Option<String>,
    symbol: Symbol,
    base_asset: String,
    quote_asset: String,
    base_precision: Option<u32>,
    quote_precision: Option<u32>,
    minimum_price_raw: Option<String>,
    minimum_volume: Option<Volume>,
    precisions: Vec<String>,
    provider_is_open: Option<i64>,
    status: TradingStatus,
    is_hot: Option<String>,
    is_recommended: Option<String>,
    is_visible: Option<String>,
    trade_area: Option<String>,
    sort_order: Option<i64>,
    open_time: Option<String>,
}

impl BitunixSpotPair {
    fn parse(value: &Value) -> Result<Self, BitunixSpotParseError> {
        let id = optional_opaque_id(value, "id")?;
        let base_asset = string_field(value, "base")?.to_owned();
        let quote_asset = string_field(value, "quote")?.to_owned();
        if base_asset.is_empty() || quote_asset.is_empty() {
            return Err(invalid("base/quote", format!("{base_asset}/{quote_asset}")));
        }

        // Bitunix Spot order examples identify symbols as BASEQUOTE.
        let request_symbol = format!("{base_asset}{quote_asset}");
        let symbol = Symbol::new(&request_symbol).map_err(|_| invalid("symbol", request_symbol))?;
        let provider_is_open = optional_integer(value, "isOpen")?;
        let status = normalize_status(provider_is_open);
        let minimum_price_raw = optional_decimal_text::<Price>(value, "minPrice")?;
        let minimum_volume = optional_decimal::<Volume>(value, "minVolume")?;
        let precisions = optional_decimal_array(value, "precisions")?;

        Ok(Self {
            id,
            symbol,
            base_asset,
            quote_asset,
            base_precision: optional_u32(value, "basePrecision")?,
            quote_precision: optional_u32(value, "quotePrecision")?,
            minimum_price_raw,
            minimum_volume,
            precisions,
            provider_is_open,
            status,
            is_hot: optional_scalar_text(value, "isHot")?,
            is_recommended: optional_scalar_text(value, "isRecommend")?,
            is_visible: optional_scalar_text(value, "isShow")?,
            trade_area: optional_string(value, "tradeArea")?,
            sort_order: optional_integer(value, "sort")?,
            open_time: optional_string(value, "openTime")?,
        })
    }

    /// Returns the opaque pair identifier supplied by Bitunix.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
    /// Returns the BASEQUOTE symbol used by Bitunix Spot REST order endpoints.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the exact provider base ticker.
    pub fn base_asset(&self) -> &str {
        &self.base_asset
    }
    /// Returns the exact provider quote ticker.
    pub fn quote_asset(&self) -> &str {
        &self.quote_asset
    }
    /// Returns base token precision as a decimal-place count.
    pub const fn base_precision(&self) -> Option<u32> {
        self.base_precision
    }
    /// Returns quote token precision as a decimal-place count.
    pub const fn quote_precision(&self) -> Option<u32> {
        self.quote_precision
    }
    /// Returns the exact minimum-price field; provider wording is ambiguous about its unit.
    pub fn minimum_price_raw(&self) -> Option<&str> {
        self.minimum_price_raw.as_deref()
    }
    /// Returns minimum trading volume, when supplied.
    pub const fn minimum_volume(&self) -> Option<Volume> {
        self.minimum_volume
    }
    /// Returns the exact precision values in provider order; their individual roles are undocumented.
    pub fn precisions(&self) -> &[String] {
        &self.precisions
    }
    /// Returns the original numeric isOpen flag.
    pub const fn provider_is_open(&self) -> Option<i64> {
        self.provider_is_open
    }
    /// Returns the conservatively normalized trading status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns the raw hot/trending flag.
    pub fn is_hot(&self) -> Option<&str> {
        self.is_hot.as_deref()
    }
    /// Returns the raw recommendation flag.
    pub fn is_recommended(&self) -> Option<&str> {
        self.is_recommended.as_deref()
    }
    /// Returns the raw visibility flag.
    pub fn is_visible(&self) -> Option<&str> {
        self.is_visible.as_deref()
    }
    /// Returns the provider trading area.
    pub fn trade_area(&self) -> Option<&str> {
        self.trade_area.as_deref()
    }
    /// Returns the provider display sort order.
    pub const fn sort_order(&self) -> Option<i64> {
        self.sort_order
    }
    /// Returns the original opening-time text without assigning a timezone.
    pub fn open_time(&self) -> Option<&str> {
        self.open_time.as_deref()
    }
}

/// Errors returned while parsing Bitunix Spot pair metadata.
#[derive(Debug, Error)]
pub enum BitunixSpotParseError {
    /// The JSON response is malformed.
    #[error("invalid Bitunix Spot JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid Bitunix Spot field `{0}`")]
    MissingField(&'static str),
    /// Bitunix returned a non-success API response.
    #[error("Bitunix API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// The provider pair ID is duplicated.
    #[error("duplicate Bitunix Spot pair ID `{0}`")]
    DuplicateId(String),
    /// The derived provider request symbol is duplicated.
    #[error("duplicate Bitunix Spot symbol `{0}`")]
    DuplicateSymbol(String),
    /// A provider value is invalid.
    #[error("invalid Bitunix Spot field `{field}` value `{value}`")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original provider value rejected by the parser.
        value: String,
    },
}

fn response_code(value: &Value) -> Result<String, BitunixSpotParseError> {
    match value.get("code") {
        Some(Value::String(raw)) => Ok(raw.clone()),
        Some(Value::Number(raw)) => Ok(raw.to_string()),
        _ => Err(BitunixSpotParseError::MissingField("code")),
    }
}

fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BitunixSpotParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BitunixSpotParseError::MissingField(field))
}

fn optional_opaque_id(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BitunixSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if !raw.is_empty() => Ok(Some(raw.clone())),
        Some(Value::Number(raw)) => Ok(Some(raw.to_string())),
        _ => Err(BitunixSpotParseError::MissingField(field)),
    }
}

fn optional_string(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BitunixSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        _ => Err(BitunixSpotParseError::MissingField(field)),
    }
}

fn optional_scalar_text(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BitunixSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        Some(Value::Number(raw)) => Ok(Some(raw.to_string())),
        _ => Err(BitunixSpotParseError::MissingField(field)),
    }
}

fn optional_integer(
    value: &Value,
    field: &'static str,
) -> Result<Option<i64>, BitunixSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(raw)) => raw
            .as_i64()
            .map(Some)
            .ok_or(BitunixSpotParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map(Some).map_err(|_| invalid(field, raw)),
        _ => Err(BitunixSpotParseError::MissingField(field)),
    }
}

fn optional_u32(value: &Value, field: &'static str) -> Result<Option<u32>, BitunixSpotParseError> {
    optional_integer(value, field)?
        .map(|number| u32::try_from(number).map_err(|_| invalid(field, number)))
        .transpose()
}

fn optional_decimal<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<T>, BitunixSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => raw.parse().map(Some).map_err(|_| invalid(field, raw)),
        Some(Value::Number(raw)) => raw
            .to_string()
            .parse()
            .map(Some)
            .map_err(|_| invalid(field, raw)),
        _ => Err(BitunixSpotParseError::MissingField(field)),
    }
}

fn optional_decimal_text<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BitunixSpotParseError> {
    let Some(raw) = optional_scalar_text(value, field)? else {
        return Ok(None);
    };
    raw.parse::<T>().map_err(|_| invalid(field, &raw))?;
    Ok(Some(raw))
}

fn optional_decimal_array(
    value: &Value,
    field: &'static str,
) -> Result<Vec<String>, BitunixSpotParseError> {
    let Some(values) = value.get(field) else {
        return Ok(Vec::new());
    };
    if values.is_null() {
        return Ok(Vec::new());
    }
    let values = values
        .as_array()
        .ok_or(BitunixSpotParseError::MissingField(field))?;
    values
        .iter()
        .map(|value| {
            let raw = match value {
                Value::String(raw) => raw.clone(),
                Value::Number(number) => number.to_string(),
                _ => return Err(BitunixSpotParseError::MissingField(field)),
            };
            raw.parse::<Price>().map_err(|_| invalid(field, &raw))?;
            Ok(raw)
        })
        .collect()
}

fn normalize_status(is_open: Option<i64>) -> TradingStatus {
    match is_open {
        Some(1) => TradingStatus::Trading,
        Some(0) => TradingStatus::Suspended,
        _ => TradingStatus::Unknown,
    }
}

fn invalid(field: &'static str, value: impl ToString) -> BitunixSpotParseError {
    BitunixSpotParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
