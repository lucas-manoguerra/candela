//! LBank API V3 Linear futures instrument metadata normalization.
//!
//! The parser retains quantity values in provider-native units because the
//! public schema does not explicitly declare a base-asset or contract-count unit.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{MinimumQuantity, QuantityIncrement, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{Notional, Price, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed LBank `POST /api/v3/market/symbols` Linear response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LbankLinearInstruments {
    instruments: Vec<LbankLinearInstrument>,
}

impl LbankLinearInstruments {
    /// Parses a successful API V3 response requested with `category=linear`.
    pub fn parse(json: &str) -> Result<Self, LbankLinearParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = integer_field(&root, "code")?;
        if code != 200 {
            return Err(LbankLinearParseError::ApiError {
                code,
                message: string_field(&root, "message")?.to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(|data| data.get("list"))
            .and_then(Value::as_array)
            .ok_or(LbankLinearParseError::MissingField("data.list"))?;
        let mut symbols = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let instrument = LbankLinearInstrument::parse(value)?;
            if !symbols.insert(instrument.symbol.clone()) {
                return Err(LbankLinearParseError::DuplicateSymbol(
                    instrument.symbol.to_string(),
                ));
            }
            instruments.push(instrument);
        }
        Ok(Self { instruments })
    }

    /// Returns instruments in provider response order.
    pub fn instruments(&self) -> &[LbankLinearInstrument] {
        &self.instruments
    }
}

/// Normalized LBank Linear futures metadata with provider quantity units retained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LbankLinearInstrument {
    symbol: Symbol,
    display_name: String,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    minimum_quantity: MinimumQuantity,
    maximum_quantity: Option<Volume>,
    minimum_order_amount: Notional,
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

impl LbankLinearInstrument {
    fn parse(value: &Value) -> Result<Self, LbankLinearParseError> {
        let raw_symbol = string_field(value, "symbol")?;
        let raw_base = string_field(value, "baseCoin")?;
        let raw_quote = string_field(value, "quoteCoin")?;
        let symbol = Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?;
        let base_asset = AssetCode::new(raw_base).map_err(|_| invalid("baseCoin", raw_base))?;
        let quote_asset = AssetCode::new(raw_quote).map_err(|_| invalid("quoteCoin", raw_quote))?;
        if raw_symbol != format!("{raw_base}{raw_quote}") {
            return Err(invalid("symbol", raw_symbol));
        }
        let category = string_field(value, "category")?;
        if category != "linear" {
            return Err(invalid("category", category));
        }

        let minimum_quantity = MinimumQuantity::new(decimal_field::<Volume>(value, "minOrderQty")?);
        let maximum_quantity = optional_decimal_field::<Volume>(value, "maxOrderQty")?;
        let minimum_order_amount = decimal_field::<Notional>(value, "minOrderAmount")?;
        // The API does not define pricePrecision as a tick increment.
        let price_precision = decimal_field::<Price>(value, "pricePrecision")?;
        if !price_precision.is_positive() {
            return Err(invalid("pricePrecision", price_precision));
        }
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

    /// Returns the exact provider symbol, e.g. `BTCUSDT`.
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
    /// Returns minimum quantity in the provider-native Linear order quantity unit.
    pub const fn minimum_quantity(&self) -> MinimumQuantity {
        self.minimum_quantity
    }
    /// Returns maximum quantity in the provider-native Linear order quantity unit.
    pub const fn maximum_quantity(&self) -> Option<Volume> {
        self.maximum_quantity
    }
    /// Returns minimum order amount; its denomination is not specified by this API schema.
    pub const fn minimum_order_amount(&self) -> Notional {
        self.minimum_order_amount
    }
    /// Returns exact provider price precision, not a synthesized tick size.
    pub const fn price_precision(&self) -> Price {
        self.price_precision
    }
    /// Returns exact provider-native quantity increment.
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
    /// Returns exact maker fee rate, including any negative rebate.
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

/// Errors returned while parsing LBank API V3 Linear metadata.
#[derive(Debug, Error)]
pub enum LbankLinearParseError {
    /// The JSON response is malformed.
    #[error("invalid LBank Linear JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid LBank Linear field `{0}`")]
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
    #[error("duplicate LBank Linear symbol `{0}`")]
    DuplicateSymbol(String),
    /// A provider value is invalid or violates the requested endpoint.
    #[error("invalid LBank Linear field `{field}` value `{value}`")]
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

fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, LbankLinearParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(LbankLinearParseError::MissingField(field))
}

fn integer_field(value: &Value, field: &'static str) -> Result<i64, LbankLinearParseError> {
    match value.get(field) {
        Some(Value::Number(number)) => number
            .as_i64()
            .ok_or(LbankLinearParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map_err(|_| invalid(field, raw)),
        _ => Err(LbankLinearParseError::MissingField(field)),
    }
}

fn decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, LbankLinearParseError> {
    let raw = string_field(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

fn optional_decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<T>, LbankLinearParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if raw.is_empty() => Ok(None),
        Some(Value::String(raw)) => raw.parse().map(Some).map_err(|_| invalid(field, raw)),
        _ => Err(LbankLinearParseError::MissingField(field)),
    }
}

fn decimal_text(value: &Value, field: &'static str) -> Result<String, LbankLinearParseError> {
    let raw = string_field(value, field)?;
    raw.parse::<Price>().map_err(|_| invalid(field, raw))?;
    Ok(raw.to_owned())
}

fn optional_timestamp_ms(
    value: &Value,
    field: &'static str,
) -> Result<Option<u64>, LbankLinearParseError> {
    let raw = string_field(value, field)?;
    let timestamp = raw.parse::<i64>().map_err(|_| invalid(field, raw))?;
    match timestamp {
        -1 => Ok(None),
        value if value >= 0 => Ok(Some(value as u64)),
        _ => Err(invalid(field, raw)),
    }
}

fn invalid(field: &'static str, value: impl ToString) -> LbankLinearParseError {
    LbankLinearParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
