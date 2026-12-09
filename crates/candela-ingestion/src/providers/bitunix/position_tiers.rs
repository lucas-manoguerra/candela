//! Bitunix futures position-tier and maintenance-margin metadata normalization.

use std::collections::BTreeSet;

use candela_domain::{
    instrument::Symbol,
    market_data::{Notional, Price},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed Bitunix `GET /api/v1/futures/position/get_position_tiers` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BitunixPositionTiers {
    tiers: Vec<BitunixPositionTier>,
}

impl BitunixPositionTiers {
    /// Parses the public position-tier response.
    pub fn parse(json: &str) -> Result<Self, BitunixPositionTierParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = response_code(&root)?;
        if code != "0" {
            return Err(BitunixPositionTierParseError::ApiError {
                code,
                message: string_field(&root, "msg").unwrap_or_default().to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(Value::as_array)
            .ok_or(BitunixPositionTierParseError::MissingField("data"))?;
        let mut identities = BTreeSet::new();
        let mut tiers = Vec::with_capacity(values.len());
        for value in values {
            let tier = BitunixPositionTier::parse(value)?;
            if !identities.insert((tier.symbol.clone(), tier.level)) {
                return Err(BitunixPositionTierParseError::DuplicateTier {
                    symbol: tier.symbol.to_string(),
                    level: tier.level,
                });
            }
            tiers.push(tier);
        }
        Ok(Self { tiers })
    }

    /// Returns tiers in provider response order.
    pub fn tiers(&self) -> &[BitunixPositionTier] {
        &self.tiers
    }
}

/// One symbol-scoped Bitunix futures position tier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BitunixPositionTier {
    symbol: Symbol,
    level: u32,
    start_value: Notional,
    end_value: Notional,
    leverage: u32,
    maintenance_margin_rate: Price,
}

impl BitunixPositionTier {
    fn parse(value: &Value) -> Result<Self, BitunixPositionTierParseError> {
        let raw_symbol = string_field(value, "symbol")?;
        let symbol = Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?;
        let level = integer_field(value, "level")?;
        let start_value = decimal_field::<Notional>(value, "startValue")?;
        let end_value = decimal_field::<Notional>(value, "endValue")?;
        let leverage = integer_field(value, "leverage")?;
        let maintenance_margin_rate = decimal_field::<Price>(value, "maintenanceMarginRate")?;

        if level == 0 {
            return Err(invalid("level", level));
        }
        if leverage == 0 {
            return Err(invalid("leverage", leverage));
        }
        if start_value > end_value {
            return Err(invalid(
                "startValue/endValue",
                format!("{start_value}/{end_value}"),
            ));
        }
        if !maintenance_margin_rate.is_positive() {
            return Err(invalid("maintenanceMarginRate", maintenance_margin_rate));
        }

        Ok(Self {
            symbol,
            level,
            start_value,
            end_value,
            leverage,
            maintenance_margin_rate,
        })
    }

    /// Returns the exact symbol this position tier applies to.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the provider's positive, symbol-scoped tier level.
    pub const fn level(&self) -> u32 {
        self.level
    }
    /// Returns the minimum tier value; its denomination is not specified by this API.
    pub const fn start_value(&self) -> Notional {
        self.start_value
    }
    /// Returns the maximum tier value; its denomination is not specified by this API.
    pub const fn end_value(&self) -> Notional {
        self.end_value
    }
    /// Returns the maximum leverage for this tier.
    pub const fn leverage(&self) -> u32 {
        self.leverage
    }
    /// Returns the exact maintenance margin rate for this tier.
    pub const fn maintenance_margin_rate(&self) -> Price {
        self.maintenance_margin_rate
    }
}

/// Errors returned while parsing Bitunix position-tier metadata.
#[derive(Debug, Error)]
pub enum BitunixPositionTierParseError {
    /// The JSON response is malformed.
    #[error("invalid Bitunix position-tier JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid Bitunix position-tier field `{0}`")]
    MissingField(&'static str),
    /// Bitunix returned a non-success API response.
    #[error("Bitunix API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// A symbol and tier-level pair occurs more than once.
    #[error("duplicate Bitunix position tier {level} for symbol `{symbol}`")]
    DuplicateTier {
        /// Provider symbol.
        symbol: String,
        /// Provider tier level.
        level: u32,
    },
    /// A provider value is invalid or inconsistent.
    #[error("invalid Bitunix position-tier field `{field}` value `{value}`")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original provider value rejected by the parser.
        value: String,
    },
}

fn response_code(value: &Value) -> Result<String, BitunixPositionTierParseError> {
    match value.get("code") {
        Some(Value::String(raw)) => Ok(raw.clone()),
        Some(Value::Number(raw)) => Ok(raw.to_string()),
        _ => Err(BitunixPositionTierParseError::MissingField("code")),
    }
}

fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BitunixPositionTierParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BitunixPositionTierParseError::MissingField(field))
}

fn integer_field(value: &Value, field: &'static str) -> Result<u32, BitunixPositionTierParseError> {
    match value.get(field) {
        Some(Value::Number(number)) => number
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| invalid(field, number)),
        Some(Value::String(raw)) => raw.parse::<u32>().map_err(|_| invalid(field, raw)),
        _ => Err(BitunixPositionTierParseError::MissingField(field)),
    }
}

fn decimal_field<T: std::str::FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, BitunixPositionTierParseError> {
    let raw = string_field(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

fn invalid(field: &'static str, value: impl ToString) -> BitunixPositionTierParseError {
    BitunixPositionTierParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
