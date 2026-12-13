//! OKX API v5 Spot instrument metadata normalization.
//!
//! Parses public metadata only; transport and canonical identity resolution remain separate.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{MinimumQuantity, PriceIncrement, QuantityIncrement, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{Notional, Price, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed OKX `GET /api/v5/public/instruments?instType=SPOT` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OkxSpotInstruments {
    instruments: Vec<OkxSpotInstrument>,
}

impl OkxSpotInstruments {
    /// Parses a complete OKX API v5 public Spot instruments response.
    pub fn parse(json: &str) -> Result<Self, OkxSpotParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = string_field(&root, "code")?;
        if code != "0" {
            return Err(OkxSpotParseError::ApiError {
                code: code.to_owned(),
                message: string_field(&root, "msg")?.to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(Value::as_array)
            .ok_or(OkxSpotParseError::MissingField("data"))?;
        let mut seen = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let instrument = OkxSpotInstrument::parse(value)?;
            if !seen.insert(instrument.instrument_id.clone()) {
                return Err(OkxSpotParseError::DuplicateInstrument(
                    instrument.instrument_id.to_string(),
                ));
            }
            instruments.push(instrument);
        }
        Ok(Self { instruments })
    }

    /// Returns instruments in provider response order.
    pub fn instruments(&self) -> &[OkxSpotInstrument] {
        &self.instruments
    }
}

/// Exact OKX Spot metadata for one instrument.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OkxSpotInstrument {
    instrument_id: Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    provider_state: String,
    status: TradingStatus,
    rule_type: String,
    price_tick: PriceIncrement,
    quantity_step: QuantityIncrement,
    minimum_quantity: MinimumQuantity,
    maximum_limit_quantity: Option<Volume>,
    maximum_market_size_usdt: Option<Notional>,
    maximum_limit_amount_usd: Option<Notional>,
    maximum_market_amount_usd: Option<Notional>,
}

impl OkxSpotInstrument {
    fn parse(value: &Value) -> Result<Self, OkxSpotParseError> {
        let instrument_type = string_field(value, "instType")?;
        if instrument_type != "SPOT" {
            return Err(invalid("instType", instrument_type));
        }
        let raw_id = string_field(value, "instId")?;
        let raw_base = string_field(value, "baseCcy")?;
        let raw_quote = string_field(value, "quoteCcy")?;
        let provider_state = string_field(value, "state")?.to_owned();
        let rule_type = string_field(value, "ruleType")?.to_owned();
        let tick = decimal_field::<Price>(value, "tickSz")?;
        let step = decimal_field::<Volume>(value, "lotSz")?;
        let minimum = decimal_field::<Volume>(value, "minSz")?;

        Ok(Self {
            instrument_id: Symbol::new(raw_id).map_err(|_| invalid("instId", raw_id))?,
            base_asset: AssetCode::new(raw_base).map_err(|_| invalid("baseCcy", raw_base))?,
            quote_asset: AssetCode::new(raw_quote).map_err(|_| invalid("quoteCcy", raw_quote))?,
            status: normalize_state(&provider_state),
            provider_state,
            rule_type,
            price_tick: PriceIncrement::new(tick).map_err(|_| invalid("tickSz", tick))?,
            quantity_step: QuantityIncrement::new(step).map_err(|_| invalid("lotSz", step))?,
            minimum_quantity: MinimumQuantity::new(minimum),
            maximum_limit_quantity: optional_decimal_field(value, "maxLmtSz")?,
            maximum_market_size_usdt: optional_notional_field(value, "maxMktSz")?,
            maximum_limit_amount_usd: optional_notional_field(value, "maxLmtAmt")?,
            maximum_market_amount_usd: optional_notional_field(value, "maxMktAmt")?,
        })
    }

    /// Returns the exact OKX instrument identifier, such as `BTC-USDT`.
    pub fn instrument_id(&self) -> &Symbol {
        &self.instrument_id
    }
    /// Returns the base asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// Returns the quote asset ticker.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
    /// Returns the original OKX instrument state.
    pub fn provider_state(&self) -> &str {
        &self.provider_state
    }
    /// Returns the conservatively normalized trading state.
    pub fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns the original OKX rule type (for example, `normal` or `pre_market`).
    pub fn rule_type(&self) -> &str {
        &self.rule_type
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
    /// Returns the maximum limit-order quantity, denominated in the base asset.
    pub fn maximum_limit_quantity(&self) -> Option<Volume> {
        self.maximum_limit_quantity
    }
    /// Returns the maximum market-order size, denominated in USDT (not base currency).
    pub fn maximum_market_size_usdt(&self) -> Option<Notional> {
        self.maximum_market_size_usdt
    }
    /// Returns the maximum limit-order amount, denominated in USD.
    pub fn maximum_limit_amount_usd(&self) -> Option<Notional> {
        self.maximum_limit_amount_usd
    }
    /// Returns the maximum market-order amount, denominated in USD.
    pub fn maximum_market_amount_usd(&self) -> Option<Notional> {
        self.maximum_market_amount_usd
    }
}

/// Errors returned while parsing OKX Spot instrument metadata.
#[derive(Debug, Error)]
pub enum OkxSpotParseError {
    /// The JSON response is malformed.
    #[error("invalid OKX Spot JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is absent or has the wrong JSON type.
    #[error("missing or invalid OKX field `{0}`")]
    MissingField(&'static str),
    /// OKX returned a non-success API response.
    #[error("OKX API error {code}: {message}")]
    ApiError {
        /// OKX error code.
        code: String,
        /// Provider error message.
        message: String,
    },
    /// The same instrument identifier appears more than once.
    #[error("duplicate OKX Spot instrument `{0}`")]
    DuplicateInstrument(String),
    /// A provider value is invalid or violates the requested endpoint.
    #[error("invalid OKX field `{field}` value `{value}`")]
    InvalidValue {
        /// Field that failed validation.
        field: &'static str,
        /// Original value rejected by the parser.
        value: String,
    },
}

fn normalize_state(state: &str) -> TradingStatus {
    match state {
        "live" => TradingStatus::Trading,
        "preopen" => TradingStatus::PreLaunch,
        "suspend" | "rebase" | "post_only" | "test" | "settling" => TradingStatus::Suspended,
        "expired" => TradingStatus::Delisted,
        _ => TradingStatus::Unknown,
    }
}

fn string_field<'a>(value: &'a Value, field: &'static str) -> Result<&'a str, OkxSpotParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(OkxSpotParseError::MissingField(field))
}
fn decimal_field<T: FromStr>(value: &Value, field: &'static str) -> Result<T, OkxSpotParseError> {
    let raw = string_field(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}
fn optional_decimal_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<Volume>, OkxSpotParseError> {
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
        _ => Err(OkxSpotParseError::MissingField(field)),
    }
}
fn optional_notional_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<Notional>, OkxSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if raw.is_empty() => Ok(None),
        Some(Value::String(raw)) => {
            let parsed = raw.parse::<Notional>().map_err(|_| invalid(field, raw))?;
            if parsed.is_zero() {
                Ok(None)
            } else {
                Ok(Some(parsed))
            }
        }
        _ => Err(OkxSpotParseError::MissingField(field)),
    }
}
fn invalid(field: &'static str, value: impl ToString) -> OkxSpotParseError {
    OkxSpotParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
