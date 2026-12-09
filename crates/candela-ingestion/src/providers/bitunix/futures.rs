//! Bitunix futures trading-pair metadata normalization.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{Symbol, TradingStatus},
    market_data::{MarketTimestamp, Price, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed Bitunix `GET /api/v1/futures/market/trading_pairs` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BitunixFuturesPairs {
    pairs: Vec<BitunixFuturesPair>,
}

impl BitunixFuturesPairs {
    /// Parses public futures pair metadata.
    pub fn parse(json: &str) -> Result<Self, BitunixFuturesParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = response_code(&root)?;
        if code != "0" {
            return Err(BitunixFuturesParseError::ApiError {
                code,
                message: string_field(&root, "msg").unwrap_or_default().to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(Value::as_array)
            .ok_or(BitunixFuturesParseError::MissingField("data"))?;
        let mut seen = BTreeSet::new();
        let mut pairs = Vec::with_capacity(values.len());
        for value in values {
            let pair = BitunixFuturesPair::parse(value)?;
            if !seen.insert(pair.symbol.clone()) {
                return Err(BitunixFuturesParseError::DuplicateSymbol(
                    pair.symbol.to_string(),
                ));
            }
            pairs.push(pair);
        }
        Ok(Self { pairs })
    }

    /// Returns pairs in provider response order.
    pub fn pairs(&self) -> &[BitunixFuturesPair] {
        &self.pairs
    }
}

/// Normalized Bitunix linear futures contract metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BitunixFuturesPair {
    symbol: Symbol,
    base_asset: String,
    quote_asset: String,
    minimum_trade_volume: Option<Volume>,
    maximum_limit_order_volume: Option<Volume>,
    maximum_market_order_volume: Option<Volume>,
    minimum_buy_price_offset: Option<Price>,
    maximum_sell_price_offset: Option<Price>,
    base_precision: Option<u32>,
    quote_precision: Option<u32>,
    minimum_leverage: Option<u32>,
    maximum_leverage: Option<u32>,
    default_leverage: Option<u32>,
    default_margin_mode: Option<String>,
    price_protection_scope: Option<Price>,
    provider_status: Option<String>,
    status: TradingStatus,
    api_trading_supported: Option<bool>,
    maximum_funding_rate: Option<Price>,
    minimum_funding_rate: Option<Price>,
    launch_time: Option<MarketTimestamp>,
    delist_time: Option<MarketTimestamp>,
}

impl BitunixFuturesPair {
    fn parse(value: &Value) -> Result<Self, BitunixFuturesParseError> {
        let raw_symbol = string_field(value, "symbol")?;
        let symbol = Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?;
        let base_asset = string_field(value, "base")?.to_owned();
        let quote_asset = string_field(value, "quote")?.to_owned();
        if base_asset.is_empty() || quote_asset.is_empty() {
            return Err(invalid("base/quote", format!("{base_asset}/{quote_asset}")));
        }

        let minimum_leverage = optional_u32(value, "minLeverage")?;
        let maximum_leverage = optional_u32(value, "maxLeverage")?;
        let default_leverage = optional_u32(value, "defaultLeverage")?;
        validate_leverage_range(minimum_leverage, default_leverage, maximum_leverage)?;

        let provider_status = optional_string(value, "symbolStatus")?;
        let status = normalize_status(provider_status.as_deref());
        Ok(Self {
            symbol,
            base_asset,
            quote_asset,
            minimum_trade_volume: optional_decimal(value, "minTradeVolume")?,
            maximum_limit_order_volume: optional_decimal(value, "maxLimitOrderVolume")?,
            maximum_market_order_volume: optional_decimal(value, "maxMarketOrderVolume")?,
            minimum_buy_price_offset: optional_decimal(value, "minBuyPriceOffset")?,
            maximum_sell_price_offset: optional_decimal(value, "maxSellPriceOffset")?,
            base_precision: optional_u32(value, "basePrecision")?,
            quote_precision: optional_u32(value, "quotePrecision")?,
            minimum_leverage,
            maximum_leverage,
            default_leverage,
            default_margin_mode: optional_scalar_text(value, "defaultMarginMode")?,
            price_protection_scope: optional_decimal(value, "priceProtectScope")?,
            provider_status,
            status,
            api_trading_supported: optional_bool(value, "isApiSupported")?,
            maximum_funding_rate: optional_decimal(value, "maxFundingRate")?,
            minimum_funding_rate: optional_decimal(value, "minFundingRate")?,
            launch_time: optional_timestamp(value, "launchTime")?,
            delist_time: optional_timestamp(value, "delistTime")?,
        })
    }

    /// Returns the exact Bitunix trading symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the base asset ticker.
    pub fn base_asset(&self) -> &str {
        &self.base_asset
    }
    /// Returns the quote asset ticker.
    pub fn quote_asset(&self) -> &str {
        &self.quote_asset
    }
    /// Returns minimum opening quantity explicitly denominated in base currency.
    pub const fn minimum_trade_volume(&self) -> Option<Volume> {
        self.minimum_trade_volume
    }
    /// Returns maximum limit-order quantity explicitly denominated in base currency.
    pub const fn maximum_limit_order_volume(&self) -> Option<Volume> {
        self.maximum_limit_order_volume
    }
    /// Returns maximum market-order quantity explicitly denominated in base currency.
    pub const fn maximum_market_order_volume(&self) -> Option<Volume> {
        self.maximum_market_order_volume
    }
    /// Returns the provider's minimum buy-price offset.
    pub const fn minimum_buy_price_offset(&self) -> Option<Price> {
        self.minimum_buy_price_offset
    }
    /// Returns the provider's maximum sell-price offset.
    pub const fn maximum_sell_price_offset(&self) -> Option<Price> {
        self.maximum_sell_price_offset
    }
    /// Returns maximum decimal places for opening quantity, not an increment.
    pub const fn base_precision(&self) -> Option<u32> {
        self.base_precision
    }
    /// Returns maximum decimal places for order price, not a tick size.
    pub const fn quote_precision(&self) -> Option<u32> {
        self.quote_precision
    }
    /// Returns the minimum leverage configured by the exchange.
    pub const fn minimum_leverage(&self) -> Option<u32> {
        self.minimum_leverage
    }
    /// Returns the maximum leverage configured by the exchange.
    pub const fn maximum_leverage(&self) -> Option<u32> {
        self.maximum_leverage
    }
    /// Returns the exchange default leverage, not account-specific leverage.
    pub const fn default_leverage(&self) -> Option<u32> {
        self.default_leverage
    }
    /// Returns the raw default margin mode because the API's encoding is inconsistent.
    pub fn default_margin_mode(&self) -> Option<&str> {
        self.default_margin_mode.as_deref()
    }
    /// Returns the exact price protection scope.
    pub const fn price_protection_scope(&self) -> Option<Price> {
        self.price_protection_scope
    }
    /// Returns the original provider symbol status.
    pub fn provider_status(&self) -> Option<&str> {
        self.provider_status.as_deref()
    }
    /// Returns normalized market trading status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns whether API trading is enabled independently of market status.
    pub const fn api_trading_supported(&self) -> Option<bool> {
        self.api_trading_supported
    }
    /// Returns the exchange maximum funding rate.
    pub const fn maximum_funding_rate(&self) -> Option<Price> {
        self.maximum_funding_rate
    }
    /// Returns the exchange minimum funding rate.
    pub const fn minimum_funding_rate(&self) -> Option<Price> {
        self.minimum_funding_rate
    }
    /// Returns contract launch time in UTC.
    pub const fn launch_time(&self) -> Option<MarketTimestamp> {
        self.launch_time
    }
    /// Returns scheduled delisting time in UTC.
    pub const fn delist_time(&self) -> Option<MarketTimestamp> {
        self.delist_time
    }
}

/// Errors returned while parsing Bitunix futures pair metadata.
#[derive(Debug, Error)]
pub enum BitunixFuturesParseError {
    /// The JSON response is malformed.
    #[error("invalid Bitunix futures JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid Bitunix futures field `{0}`")]
    MissingField(&'static str),
    /// Bitunix returned a non-success API response.
    #[error("Bitunix API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// The provider returned a duplicate symbol.
    #[error("duplicate Bitunix futures symbol `{0}`")]
    DuplicateSymbol(String),
    /// A provider value is invalid or inconsistent.
    #[error("invalid Bitunix futures field `{field}` value `{value}`")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original provider value rejected by the parser.
        value: String,
    },
}

fn validate_leverage_range(
    minimum: Option<u32>,
    default: Option<u32>,
    maximum: Option<u32>,
) -> Result<(), BitunixFuturesParseError> {
    if minimum == Some(0) || default == Some(0) || maximum == Some(0) {
        return Err(invalid("leverage", "must be positive"));
    }
    if matches!((minimum, default), (Some(min), Some(value)) if value < min) {
        return Err(invalid("defaultLeverage", default.unwrap()));
    }
    if matches!((default, maximum), (Some(value), Some(max)) if value > max) {
        return Err(invalid("defaultLeverage", default.unwrap()));
    }
    if matches!((minimum, maximum), (Some(min), Some(max)) if min > max) {
        return Err(invalid(
            "minLeverage/maxLeverage",
            format!("{minimum:?}/{maximum:?}"),
        ));
    }
    Ok(())
}

fn normalize_status(status: Option<&str>) -> TradingStatus {
    match status {
        Some("OPEN") => TradingStatus::Trading,
        Some("CANCEL_ONLY" | "STOP") => TradingStatus::Suspended,
        _ => TradingStatus::Unknown,
    }
}

fn response_code(value: &Value) -> Result<String, BitunixFuturesParseError> {
    match value.get("code") {
        Some(Value::String(raw)) => Ok(raw.clone()),
        Some(Value::Number(raw)) => Ok(raw.to_string()),
        _ => Err(BitunixFuturesParseError::MissingField("code")),
    }
}

fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BitunixFuturesParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BitunixFuturesParseError::MissingField(field))
}

fn optional_string(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BitunixFuturesParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        _ => Err(BitunixFuturesParseError::MissingField(field)),
    }
}

fn optional_scalar_text(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BitunixFuturesParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        Some(Value::Number(raw)) => Ok(Some(raw.to_string())),
        _ => Err(BitunixFuturesParseError::MissingField(field)),
    }
}

fn optional_bool(
    value: &Value,
    field: &'static str,
) -> Result<Option<bool>, BitunixFuturesParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(raw)) => Ok(Some(*raw)),
        _ => Err(BitunixFuturesParseError::MissingField(field)),
    }
}

fn optional_u32(
    value: &Value,
    field: &'static str,
) -> Result<Option<u32>, BitunixFuturesParseError> {
    let Some(raw) = value.get(field) else {
        return Ok(None);
    };
    if raw.is_null() {
        return Ok(None);
    }
    let parsed = match raw {
        Value::Number(number) => number.as_u64().and_then(|value| u32::try_from(value).ok()),
        Value::String(text) => text.parse::<u32>().ok(),
        _ => None,
    };
    parsed
        .map(Some)
        .ok_or(BitunixFuturesParseError::MissingField(field))
}

fn optional_decimal<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<T>, BitunixFuturesParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => raw.parse().map(Some).map_err(|_| invalid(field, raw)),
        Some(Value::Number(raw)) => raw
            .to_string()
            .parse()
            .map(Some)
            .map_err(|_| invalid(field, raw)),
        _ => Err(BitunixFuturesParseError::MissingField(field)),
    }
}

fn optional_timestamp(
    value: &Value,
    field: &'static str,
) -> Result<Option<MarketTimestamp>, BitunixFuturesParseError> {
    let Some(raw) = value.get(field) else {
        return Ok(None);
    };
    if raw.is_null() {
        return Ok(None);
    }
    let milliseconds = match raw {
        Value::Number(number) => number
            .as_i64()
            .ok_or(BitunixFuturesParseError::MissingField(field))?,
        Value::String(text) => text.parse::<i64>().map_err(|_| invalid(field, text))?,
        _ => return Err(BitunixFuturesParseError::MissingField(field)),
    };
    if milliseconds < 0 {
        return Err(invalid(field, milliseconds));
    }
    MarketTimestamp::from_unix_nanoseconds(i128::from(milliseconds) * 1_000_000)
        .map(Some)
        .map_err(|_| invalid(field, milliseconds))
}

fn invalid(field: &'static str, value: impl ToString) -> BitunixFuturesParseError {
    BitunixFuturesParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
