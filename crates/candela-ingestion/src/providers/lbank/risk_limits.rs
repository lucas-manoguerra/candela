//! LBank API V3 Linear futures risk-limit tier normalization.

use std::collections::BTreeSet;

use candela_domain::{
    instrument::Symbol,
    market_data::{Notional, Price},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed LBank `POST /api/v3/market/risk-limit` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LbankLinearRiskLimits {
    tiers: Vec<LbankLinearRiskTier>,
}

impl LbankLinearRiskLimits {
    /// Parses a successful API V3 response for one Linear symbol.
    pub fn parse(json: &str) -> Result<Self, LbankRiskLimitParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = integer_field(&root, "code")?;
        if code != 200 {
            return Err(LbankRiskLimitParseError::ApiError {
                code,
                message: string_field(&root, "message")?.to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(|data| data.get("list"))
            .and_then(Value::as_array)
            .ok_or(LbankRiskLimitParseError::MissingField("data.list"))?;
        let mut identities = BTreeSet::new();
        let mut tiers = Vec::with_capacity(values.len());
        for value in values {
            let tier = LbankLinearRiskTier::parse(value)?;
            if !identities.insert((tier.symbol.clone(), tier.id.clone())) {
                return Err(LbankRiskLimitParseError::DuplicateTier {
                    symbol: tier.symbol.to_string(),
                    id: tier.id.clone(),
                });
            }
            tiers.push(tier);
        }
        Ok(Self { tiers })
    }

    /// Returns risk tiers in provider response order.
    pub fn tiers(&self) -> &[LbankLinearRiskTier] {
        &self.tiers
    }
}

/// One symbol-scoped LBank Linear risk tier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LbankLinearRiskTier {
    id: String,
    symbol: Symbol,
    risk_limit_value: Notional,
    maintenance_margin_ratio: Price,
    initial_margin_rate: Price,
    maximum_leverage: Price,
    maintenance_margin_deduction: Notional,
}

impl LbankLinearRiskTier {
    fn parse(value: &Value) -> Result<Self, LbankRiskLimitParseError> {
        let raw_id = match value.get("id") {
            Some(Value::String(raw)) => raw.clone(),
            Some(Value::Number(raw)) => raw.to_string(),
            _ => return Err(LbankRiskLimitParseError::MissingField("id")),
        };
        if raw_id.is_empty() {
            return Err(invalid("id", raw_id));
        }
        let raw_symbol = string_field(value, "symbol")?;
        let symbol = Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?;
        let risk_limit_value = decimal_field::<Notional>(value, "riskLimitValue")?;
        let maintenance_margin_ratio = positive_decimal_field(value, "maintenanceMargin")?;
        let initial_margin_rate = positive_decimal_field(value, "initialMargin")?;
        let maximum_leverage = positive_decimal_field(value, "maxLeverage")?;
        let maintenance_margin_deduction = decimal_field::<Notional>(value, "mmDeduction")?;

        Ok(Self {
            id: raw_id,
            symbol,
            risk_limit_value,
            maintenance_margin_ratio,
            initial_margin_rate,
            maximum_leverage,
            maintenance_margin_deduction,
        })
    }

    /// Returns the provider risk tier identifier, scoped to its symbol.
    pub fn id(&self) -> &str {
        &self.id
    }
    /// Returns the exact provider symbol this tier applies to.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the exact risk limit value; its denomination is not specified here.
    pub const fn risk_limit_value(&self) -> Notional {
        self.risk_limit_value
    }
    /// Returns the exact maintenance margin ratio.
    pub const fn maintenance_margin_ratio(&self) -> Price {
        self.maintenance_margin_ratio
    }
    /// Returns the exact initial margin rate.
    pub const fn initial_margin_rate(&self) -> Price {
        self.initial_margin_rate
    }
    /// Returns the exact maximum leverage value.
    pub const fn maximum_leverage(&self) -> Price {
        self.maximum_leverage
    }
    /// Returns the exact maintenance margin deduction; its denomination is unspecified.
    pub const fn maintenance_margin_deduction(&self) -> Notional {
        self.maintenance_margin_deduction
    }
}

/// Errors returned while parsing LBank API V3 Linear risk-limit metadata.
#[derive(Debug, Error)]
pub enum LbankRiskLimitParseError {
    /// The JSON response is malformed.
    #[error("invalid LBank risk-limit JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid LBank risk-limit field `{0}`")]
    MissingField(&'static str),
    /// LBank returned a non-success API response.
    #[error("LBank API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: i64,
        /// Provider response message.
        message: String,
    },
    /// A symbol and risk tier identifier pair occurs more than once.
    #[error("duplicate LBank risk tier `{id}` for symbol `{symbol}`")]
    DuplicateTier {
        /// Provider symbol.
        symbol: String,
        /// Provider risk tier identifier.
        id: String,
    },
    /// A provider value is invalid or outside the supported domain range.
    #[error("invalid LBank risk-limit field `{field}` value `{value}`")]
    InvalidValue {
        /// Field that failed validation.
        field: &'static str,
        /// Original value rejected by the parser.
        value: String,
    },
}

fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, LbankRiskLimitParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(LbankRiskLimitParseError::MissingField(field))
}

fn integer_field(value: &Value, field: &'static str) -> Result<i64, LbankRiskLimitParseError> {
    match value.get(field) {
        Some(Value::Number(number)) => number
            .as_i64()
            .ok_or(LbankRiskLimitParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map_err(|_| invalid(field, raw)),
        _ => Err(LbankRiskLimitParseError::MissingField(field)),
    }
}

fn decimal_field<T: std::str::FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, LbankRiskLimitParseError> {
    let raw = string_field(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

fn positive_decimal_field(
    value: &Value,
    field: &'static str,
) -> Result<Price, LbankRiskLimitParseError> {
    let parsed = decimal_field::<Price>(value, field)?;
    if !parsed.is_positive() {
        return Err(invalid(field, parsed));
    }
    Ok(parsed)
}

fn invalid(field: &'static str, value: impl ToString) -> LbankRiskLimitParseError {
    LbankRiskLimitParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
