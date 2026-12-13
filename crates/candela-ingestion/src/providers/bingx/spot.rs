//! BingX Spot trading-symbol metadata normalization.
//!
//! Parses public metadata only. HTTP transport and canonical identity resolution remain separate.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{MinimumQuantity, PriceIncrement, QuantityIncrement, Symbol, TradingStatus},
    market_data::{Notional, Price, Volume},
};
use serde_json::{Number, Value};
use thiserror::Error;

/// Parsed BingX `GET /openApi/spot/v1/common/symbols` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BingxSpotSymbols {
    symbols: Vec<BingxSpotInstrument>,
}

impl BingxSpotSymbols {
    /// Parses a complete BingX public Spot symbols response.
    pub fn parse(json: &str) -> Result<Self, BingxSpotParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = response_code(&root)?;
        if code != "0" {
            return Err(BingxSpotParseError::ApiError {
                code,
                message: string_field(&root, "msg").unwrap_or_default().to_owned(),
            });
        }

        let values = root
            .get("data")
            .and_then(|data| data.get("symbols"))
            .and_then(Value::as_array)
            .ok_or(BingxSpotParseError::MissingField("data.symbols"))?;
        let mut seen = BTreeSet::new();
        let mut symbols = Vec::with_capacity(values.len());
        for value in values {
            let instrument = BingxSpotInstrument::parse(value)?;
            if !seen.insert(instrument.symbol.clone()) {
                return Err(BingxSpotParseError::DuplicateSymbol(
                    instrument.symbol.to_string(),
                ));
            }
            symbols.push(instrument);
        }
        Ok(Self { symbols })
    }

    /// Returns parsed symbols in provider response order.
    pub fn symbols(&self) -> &[BingxSpotInstrument] {
        &self.symbols
    }
}

/// Exact BingX Spot metadata for one trading pair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BingxSpotInstrument {
    symbol: Symbol,
    base_asset: String,
    quote_asset: String,
    display_name: Option<String>,
    provider_status: i64,
    status: TradingStatus,
    api_state_buy: Option<bool>,
    api_state_sell: Option<bool>,
    price_tick: PriceIncrement,
    quantity_step: QuantityIncrement,
    minimum_quantity: MinimumQuantity,
    maximum_quantity: Volume,
    minimum_notional: Notional,
    maximum_notional: Option<Notional>,
    provider_maximum_market_notional: Option<String>,
    online_at_ms: Option<u64>,
    offline_at_ms: Option<u64>,
    maintenance_at_ms: Option<u64>,
}

impl BingxSpotInstrument {
    fn parse(value: &Value) -> Result<Self, BingxSpotParseError> {
        let raw_symbol = string_field(value, "symbol")?;
        let (raw_base, raw_quote) = split_symbol(raw_symbol)?;
        let provider_status = integer_field(value, "status")?;
        let price_tick = decimal_field::<Price>(value, "tickSize")?;
        let quantity_step = decimal_field::<Volume>(value, "stepSize")?;

        Ok(Self {
            symbol: Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?,
            base_asset: raw_base.to_owned(),
            quote_asset: raw_quote.to_owned(),
            display_name: optional_string_field(value, "displayName")?,
            provider_status,
            status: normalize_status(provider_status),
            api_state_buy: optional_bool_field(value, "apiStateBuy")?,
            api_state_sell: optional_bool_field(value, "apiStateSell")?,
            price_tick: PriceIncrement::new(price_tick)
                .map_err(|_| invalid("tickSize", price_tick))?,
            quantity_step: QuantityIncrement::new(quantity_step)
                .map_err(|_| invalid("stepSize", quantity_step))?,
            minimum_quantity: MinimumQuantity::new(decimal_field(value, "minQty")?),
            maximum_quantity: decimal_field(value, "maxQty")?,
            minimum_notional: decimal_field(value, "minNotional")?,
            maximum_notional: optional_notional_field(value, "maxNotional")?,
            provider_maximum_market_notional: optional_raw_numeric_field(
                value,
                "maxMarketNotional",
            )?,
            online_at_ms: optional_timestamp_field(value, "timeOnline")?,
            offline_at_ms: optional_timestamp_field(value, "offTime")?,
            maintenance_at_ms: optional_timestamp_field(value, "maintainTime")?,
        })
    }

    /// Returns the exact provider trading-pair symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the raw base-asset ticker segment parsed from BingX's `BASE-QUOTE` symbol.
    ///
    /// This provider code is not a canonical Candela `AssetCode` and is not identity-resolved.
    pub fn base_asset(&self) -> &str {
        &self.base_asset
    }
    /// Returns the raw quote-asset ticker segment parsed from BingX's `BASE-QUOTE` symbol.
    ///
    /// This provider code is not a canonical Candela `AssetCode` and is not identity-resolved.
    pub fn quote_asset(&self) -> &str {
        &self.quote_asset
    }
    /// Returns the provider display name when supplied.
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }
    /// Returns the original numeric BingX status without interpreting unknown values.
    pub fn provider_status(&self) -> i64 {
        self.provider_status
    }
    /// Returns the conservative normalized trading status (`1` active, `0` inactive).
    pub fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns the optional provider permission for buy-side API trading.
    pub fn api_state_buy(&self) -> Option<bool> {
        self.api_state_buy
    }
    /// Returns the optional provider permission for sell-side API trading.
    pub fn api_state_sell(&self) -> Option<bool> {
        self.api_state_sell
    }
    /// Returns the exact minimum price increment.
    pub fn price_tick(&self) -> PriceIncrement {
        self.price_tick
    }
    /// Returns the exact base-asset quantity increment.
    pub fn quantity_step(&self) -> QuantityIncrement {
        self.quantity_step
    }
    /// Returns the minimum order quantity, denominated in the base asset.
    pub fn minimum_quantity(&self) -> MinimumQuantity {
        self.minimum_quantity
    }
    /// Returns the maximum order quantity in base-asset units.
    pub fn maximum_quantity(&self) -> Volume {
        self.maximum_quantity
    }
    /// Returns the minimum order value, denominated in the quote asset.
    pub fn minimum_notional(&self) -> Notional {
        self.minimum_notional
    }
    /// Returns the maximum order value in quote-asset units, when bounded.
    pub fn maximum_notional(&self) -> Option<Notional> {
        self.maximum_notional
    }
    /// Returns the raw optional `maxMarketNotional` field not covered by the public Spot reference.
    ///
    /// The provider's `-1` sentinel and any future values are preserved without assigning semantics.
    pub fn provider_maximum_market_notional(&self) -> Option<&str> {
        self.provider_maximum_market_notional.as_deref()
    }
    /// Returns the provider's online timestamp in Unix milliseconds, if nonzero.
    pub fn online_at_ms(&self) -> Option<u64> {
        self.online_at_ms
    }
    /// Returns the provider's offline timestamp in Unix milliseconds, if nonzero.
    pub fn offline_at_ms(&self) -> Option<u64> {
        self.offline_at_ms
    }
    /// Returns the provider's maintenance timestamp in Unix milliseconds, if nonzero.
    pub fn maintenance_at_ms(&self) -> Option<u64> {
        self.maintenance_at_ms
    }
}

/// Errors returned while parsing BingX Spot symbol metadata.
#[derive(Debug, Error)]
pub enum BingxSpotParseError {
    /// The JSON response is malformed.
    #[error("invalid BingX Spot JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is absent or has an unsupported JSON type.
    #[error("missing or invalid BingX field `{0}`")]
    MissingField(&'static str),
    /// BingX returned a non-success API response.
    #[error("BingX API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// A trading pair appears more than once in one response.
    #[error("BingX Spot response contains duplicate symbol `{0}`")]
    DuplicateSymbol(String),
    /// A provider value cannot be represented by the corresponding domain type.
    #[error("invalid BingX field `{field}` value `{value}`")]
    InvalidValue {
        /// Field that failed validation.
        field: &'static str,
        /// Original value rejected by the parser.
        value: String,
    },
}

fn normalize_status(status: i64) -> TradingStatus {
    match status {
        1 => TradingStatus::Trading,
        0 => TradingStatus::Suspended,
        _ => TradingStatus::Unknown,
    }
}

fn response_code(value: &Value) -> Result<String, BingxSpotParseError> {
    match value.get("code") {
        Some(Value::String(code)) => Ok(code.clone()),
        Some(Value::Number(code)) => Ok(code.to_string()),
        _ => Err(BingxSpotParseError::MissingField("code")),
    }
}

fn split_symbol(symbol: &str) -> Result<(&str, &str), BingxSpotParseError> {
    let Some((base, quote)) = symbol.split_once('-') else {
        return Err(invalid("symbol", symbol));
    };
    if base.is_empty() || quote.is_empty() || quote.contains('-') {
        return Err(invalid("symbol", symbol));
    }
    Ok((base, quote))
}

fn string_field<'a>(value: &'a Value, field: &'static str) -> Result<&'a str, BingxSpotParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BingxSpotParseError::MissingField(field))
}

fn optional_string_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BingxSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        _ => Err(BingxSpotParseError::MissingField(field)),
    }
}

fn optional_bool_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<bool>, BingxSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(raw)) => Ok(Some(*raw)),
        _ => Err(BingxSpotParseError::MissingField(field)),
    }
}

fn integer_field(value: &Value, field: &'static str) -> Result<i64, BingxSpotParseError> {
    match value.get(field) {
        Some(Value::Number(number)) => number
            .as_i64()
            .ok_or(BingxSpotParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map_err(|_| invalid(field, raw)),
        _ => Err(BingxSpotParseError::MissingField(field)),
    }
}

fn number_text(number: &Number) -> String {
    number.to_string()
}

fn decimal_text(value: &Value, field: &'static str) -> Result<String, BingxSpotParseError> {
    let raw = match value.get(field) {
        Some(Value::Number(number)) => number_text(number),
        Some(Value::String(raw)) => raw.clone(),
        _ => return Err(BingxSpotParseError::MissingField(field)),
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

    let decimal_position = i32::try_from(whole.len())
        .map_err(|_| ())?
        .checked_add(exponent)
        .ok_or(())?;
    let expanded = if decimal_position <= 0 {
        format!("0.{}{digits}", "0".repeat((-decimal_position) as usize))
    } else if decimal_position as usize >= digits.len() {
        format!(
            "{digits}{}",
            "0".repeat(decimal_position as usize - digits.len())
        )
    } else {
        let position = decimal_position as usize;
        format!("{}.{}", &digits[..position], &digits[position..])
    };
    Ok(format!("{sign}{expanded}"))
}

fn decimal_field<T: FromStr>(value: &Value, field: &'static str) -> Result<T, BingxSpotParseError> {
    let raw = decimal_text(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

fn optional_notional_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<Notional>, BingxSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        _ => {
            let raw = decimal_text(value, field)?;
            raw.parse().map(Some).map_err(|_| invalid(field, raw))
        }
    }
}

fn optional_raw_numeric_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BingxSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => Ok(Some(number.to_string())),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        _ => Err(BingxSpotParseError::MissingField(field)),
    }
}

fn optional_timestamp_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<u64>, BingxSpotParseError> {
    let raw = match value.get(field) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(raw)) => raw.clone(),
        _ => return Err(BingxSpotParseError::MissingField(field)),
    };
    let timestamp = raw.parse::<u64>().map_err(|_| invalid(field, raw))?;
    Ok((timestamp != 0).then_some(timestamp))
}

fn invalid(field: &'static str, value: impl ToString) -> BingxSpotParseError {
    BingxSpotParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
