//! LBank API V3 Spot instrument metadata normalization.
//!
//! Parses public market metadata only; request timestamp generation, HTTP
//! transport, and canonical identity resolution remain outside this adapter.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{MinimumQuantity, QuantityIncrement, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{Notional, Price, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed LBank `POST /api/v3/market/symbols` Spot response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LbankSpotInstruments {
    instruments: Vec<LbankSpotInstrument>,
}

impl LbankSpotInstruments {
    /// Parses a successful API V3 response requested with `category=spot`.
    pub fn parse(json: &str) -> Result<Self, LbankSpotParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = integer_field(&root, "code")?;
        if code != 200 {
            return Err(LbankSpotParseError::ApiError {
                code,
                message: string_field(&root, "message")?.to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(|data| data.get("list"))
            .and_then(Value::as_array)
            .ok_or(LbankSpotParseError::MissingField("data.list"))?;
        let mut symbols = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let instrument = LbankSpotInstrument::parse(value)?;
            if !symbols.insert(instrument.symbol.clone()) {
                return Err(LbankSpotParseError::DuplicateSymbol(
                    instrument.symbol.to_string(),
                ));
            }
            instruments.push(instrument);
        }
        Ok(Self { instruments })
    }

    /// Returns instruments in provider response order.
    pub fn instruments(&self) -> &[LbankSpotInstrument] {
        &self.instruments
    }
}

/// Normalized LBank Spot metadata, retaining provider-native precision semantics.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LbankSpotInstrument {
    symbol: Symbol,
    display_name: String,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    minimum_quantity: MinimumQuantity,
    maximum_quantity: Option<Volume>,
    minimum_order_amount: Notional,
    maximum_order_amount: Option<Notional>,
    price_precision: Price,
    quantity_increment: QuantityIncrement,
    status_text: String,
    provider_state: i64,
    status: TradingStatus,
    maker_fee_rate: String,
    taker_fee_rate: String,
    buy_limit_price_ratio: String,
    sell_limit_price_ratio: String,
    next_status_change_at_ms: Option<u64>,
}

impl LbankSpotInstrument {
    fn parse(value: &Value) -> Result<Self, LbankSpotParseError> {
        let raw_symbol = string_field(value, "symbol")?;
        let raw_base = string_field(value, "baseCoin")?;
        let raw_quote = string_field(value, "quoteCoin")?;
        let symbol = Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?;
        let base_asset = AssetCode::new(raw_base).map_err(|_| invalid("baseCoin", raw_base))?;
        let quote_asset = AssetCode::new(raw_quote).map_err(|_| invalid("quoteCoin", raw_quote))?;
        let expected_symbol = format!(
            "{}_{}",
            raw_base.to_ascii_lowercase(),
            raw_quote.to_ascii_lowercase()
        );
        if raw_symbol != expected_symbol {
            return Err(invalid("symbol", raw_symbol));
        }
        let category = string_field(value, "category")?;
        if category != "spot" {
            return Err(invalid("category", category));
        }

        let minimum_quantity = MinimumQuantity::new(decimal_field::<Volume>(value, "minOrderQty")?);
        let maximum_quantity = optional_decimal_field::<Volume>(value, "maxOrderQty")?;
        let minimum_order_amount = decimal_field::<Notional>(value, "minOrderAmount")?;
        let maximum_order_amount = optional_decimal_field::<Notional>(value, "maxOrderAmount")?;
        // The API does not define pricePrecision as a tick increment.
        let price_precision = decimal_field::<Price>(value, "pricePrecision")?;
        if !price_precision.is_positive() {
            return Err(invalid("pricePrecision", price_precision));
        }
        // LBank explicitly documents quantityPrecision as a decimal increment.
        let quantity_step = decimal_field::<Volume>(value, "quantityPrecision")?;
        let quantity_increment = QuantityIncrement::new(quantity_step)
            .map_err(|_| invalid("quantityPrecision", quantity_step))?;
        let status_text = string_field(value, "status")?.to_owned();
        let provider_state = integer_field(value, "state")?;

        Ok(Self {
            symbol,
            display_name: string_field(value, "symbolName")?.to_owned(),
            base_asset,
            quote_asset,
            minimum_quantity,
            maximum_quantity,
            minimum_order_amount,
            maximum_order_amount,
            price_precision,
            quantity_increment,
            status: normalize_status(&status_text, provider_state),
            status_text,
            provider_state,
            maker_fee_rate: decimal_text(value, "makerFeeRate")?,
            taker_fee_rate: decimal_text(value, "takerFeeRate")?,
            buy_limit_price_ratio: decimal_text(value, "buyLimitPriceRatio")?,
            sell_limit_price_ratio: decimal_text(value, "sellLimitPriceRatio")?,
            next_status_change_at_ms: optional_timestamp_ms(value, "lastDateTime")?,
        })
    }

    /// Returns the exact provider symbol, e.g. `btc_usdt`.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the provider display alias.
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    /// Returns the base asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// Returns the quote asset ticker.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
    /// Returns minimum order quantity in the Spot native quantity unit.
    pub const fn minimum_quantity(&self) -> MinimumQuantity {
        self.minimum_quantity
    }
    /// Returns maximum order quantity, when supplied.
    pub const fn maximum_quantity(&self) -> Option<Volume> {
        self.maximum_quantity
    }
    /// Returns minimum order amount; its denomination is not specified by this API schema.
    pub const fn minimum_order_amount(&self) -> Notional {
        self.minimum_order_amount
    }
    /// Returns maximum order amount; its denomination is not specified by this API schema.
    pub const fn maximum_order_amount(&self) -> Option<Notional> {
        self.maximum_order_amount
    }
    /// Returns exact provider price precision, not a synthesized tick size.
    pub const fn price_precision(&self) -> Price {
        self.price_precision
    }
    /// Returns exact base-quantity increment documented by LBank.
    pub const fn quantity_increment(&self) -> QuantityIncrement {
        self.quantity_increment
    }
    /// Returns original provider status string.
    pub fn provider_status(&self) -> &str {
        &self.status_text
    }
    /// Returns original provider state integer.
    pub const fn provider_state(&self) -> i64 {
        self.provider_state
    }
    /// Returns conservatively normalized trading status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns exact maker fee rate.
    pub fn maker_fee_rate(&self) -> &str {
        &self.maker_fee_rate
    }
    /// Returns exact taker fee rate.
    pub fn taker_fee_rate(&self) -> &str {
        &self.taker_fee_rate
    }
    /// Returns exact buy-side price limit ratio.
    pub fn buy_limit_price_ratio(&self) -> &str {
        &self.buy_limit_price_ratio
    }
    /// Returns exact sell-side price limit ratio.
    pub fn sell_limit_price_ratio(&self) -> &str {
        &self.sell_limit_price_ratio
    }
    /// Returns next scheduled status transition in Unix milliseconds.
    pub const fn next_status_change_at_ms(&self) -> Option<u64> {
        self.next_status_change_at_ms
    }
}

/// Errors returned while parsing LBank API V3 Spot metadata.
#[derive(Debug, Error)]
pub enum LbankSpotParseError {
    /// The JSON response is malformed.
    #[error("invalid LBank Spot JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid LBank Spot field `{0}`")]
    MissingField(&'static str),
    /// LBank returned a non-success API response.
    #[error("LBank API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: i64,
        /// Provider response message.
        message: String,
    },
    /// The same provider symbol occurs more than once.
    #[error("duplicate LBank Spot symbol `{0}`")]
    DuplicateSymbol(String),
    /// A provider value is invalid or violates the requested endpoint.
    #[error("invalid LBank Spot field `{field}` value `{value}`")]
    InvalidValue {
        /// Field that failed validation.
        field: &'static str,
        /// Original value rejected by the parser.
        value: String,
    },
}

fn normalize_status(status: &str, state: i64) -> TradingStatus {
    match (status, state) {
        ("online", 1) => TradingStatus::Trading,
        ("offline", _) | (_, 0) => TradingStatus::Suspended,
        _ => TradingStatus::Unknown,
    }
}

fn string_field<'a>(value: &'a Value, field: &'static str) -> Result<&'a str, LbankSpotParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(LbankSpotParseError::MissingField(field))
}

fn integer_field(value: &Value, field: &'static str) -> Result<i64, LbankSpotParseError> {
    match value.get(field) {
        Some(Value::Number(number)) => number
            .as_i64()
            .ok_or(LbankSpotParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map_err(|_| invalid(field, raw)),
        _ => Err(LbankSpotParseError::MissingField(field)),
    }
}

fn decimal_field<T: FromStr>(value: &Value, field: &'static str) -> Result<T, LbankSpotParseError> {
    let raw = string_field(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

fn optional_decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<T>, LbankSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if raw.is_empty() => Ok(None),
        Some(Value::String(raw)) => {
            let parsed: T = raw.parse().map_err(|_| invalid(field, raw))?;
            Ok(Some(parsed))
        }
        _ => Err(LbankSpotParseError::MissingField(field)),
    }
}

fn decimal_text(value: &Value, field: &'static str) -> Result<String, LbankSpotParseError> {
    let raw = string_field(value, field)?;
    // Fee rates may be negative for maker rebates; preserve their signed decimal form.
    raw.parse::<Price>().map_err(|_| invalid(field, raw))?;
    Ok(raw.to_owned())
}

fn optional_timestamp_ms(
    value: &Value,
    field: &'static str,
) -> Result<Option<u64>, LbankSpotParseError> {
    let raw = string_field(value, field)?;
    let timestamp = raw.parse::<i64>().map_err(|_| invalid(field, raw))?;
    match timestamp {
        -1 => Ok(None),
        value if value >= 0 => Ok(Some(value as u64)),
        _ => Err(invalid(field, raw)),
    }
}

fn invalid(field: &'static str, value: impl ToString) -> LbankSpotParseError {
    LbankSpotParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
