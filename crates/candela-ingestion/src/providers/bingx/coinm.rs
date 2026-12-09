//! BingX Coin-M (CSwap) perpetual contract metadata normalization.
use std::collections::BTreeSet;

use candela_domain::{
    instrument::{MinimumQuantity, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Notional, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed BingX `GET /openApi/cswap/v1/market/contracts` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BingxCoinmContracts {
    contracts: Vec<BingxCoinmContract>,
}

impl BingxCoinmContracts {
    /// Parses the complete public Coin-M contract response.
    pub fn parse(json: &str) -> Result<Self, BingxCoinmParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = response_code(&root)?;
        if code != "0" {
            return Err(BingxCoinmParseError::ApiError {
                code,
                message: string_field(&root, "msg")?.to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(Value::as_array)
            .ok_or(BingxCoinmParseError::MissingField("data"))?;
        let mut symbols = BTreeSet::new();
        let mut contracts = Vec::with_capacity(values.len());
        for value in values {
            let contract = BingxCoinmContract::parse(value)?;
            if !symbols.insert(contract.symbol.clone()) {
                return Err(BingxCoinmParseError::DuplicateSymbol(
                    contract.symbol.to_string(),
                ));
            }
            contracts.push(contract);
        }
        Ok(Self { contracts })
    }

    /// Returns contracts in provider response order.
    pub fn contracts(&self) -> &[BingxCoinmContract] {
        &self.contracts
    }
}

/// Normalized BingX inverse perpetual contract metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BingxCoinmContract {
    symbol: Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    settlement_asset: AssetCode,
    price_precision: u32,
    minimum_contract_value_usd: Notional,
    minimum_trade_value_usd: Notional,
    minimum_quantity_contracts: MinimumQuantity,
    provider_status: i64,
    status: TradingStatus,
    listed_at: Option<MarketTimestamp>,
}

impl BingxCoinmContract {
    fn parse(value: &Value) -> Result<Self, BingxCoinmParseError> {
        let raw_symbol = string_field(value, "symbol")?;
        let symbol = Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?;
        let (base, quote) = raw_symbol
            .split_once('-')
            .ok_or_else(|| invalid("symbol", raw_symbol))?;
        if base.is_empty() || quote != "USD" || base.contains('-') {
            return Err(invalid("symbol", raw_symbol));
        }
        let base_asset = AssetCode::new(base).map_err(|_| invalid("symbol", raw_symbol))?;
        let quote_asset = AssetCode::new(quote).map_err(|_| invalid("symbol", raw_symbol))?;
        // BingX documents Coin-M as coin-margined: settlement uses the base asset.
        let settlement_asset = base_asset.clone();

        let raw_precision = integer_field(value, "pricePrecision")?;
        let price_precision =
            u32::try_from(raw_precision).map_err(|_| invalid("pricePrecision", raw_precision))?;
        let minimum_contract_value_usd = decimal_field::<Notional>(value, "minTickSize")?;
        let minimum_trade_value_usd = decimal_field::<Notional>(value, "minTradeValue")?;
        let minimum_quantity_contracts =
            MinimumQuantity::new(decimal_field::<Volume>(value, "minQty")?);
        let provider_status = integer_field(value, "status")?;
        let listed_at = optional_timestamp(value, "timeOnline")?;

        Ok(Self {
            symbol,
            base_asset,
            quote_asset,
            settlement_asset,
            price_precision,
            minimum_contract_value_usd,
            minimum_trade_value_usd,
            minimum_quantity_contracts,
            provider_status,
            status: normalize_status(provider_status),
            listed_at,
        })
    }

    /// Exact provider symbol, e.g. `BTC-USD`.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Base asset parsed from the documented `BASE-USD` symbol format.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// USD quote asset from the documented Coin-M symbol format.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
    /// Coin-M settlement asset; BingX documents settlement in the base asset.
    pub fn settlement_asset(&self) -> &AssetCode {
        &self.settlement_asset
    }
    /// Number of decimal places accepted for price; not a price tick size.
    pub const fn price_precision(&self) -> u32 {
        self.price_precision
    }
    /// Provider `minTickSize`, documented as a minimum contract value in USD.
    pub const fn minimum_contract_value_usd(&self) -> Notional {
        self.minimum_contract_value_usd
    }
    /// Minimum trade value denominated in USD.
    pub const fn minimum_trade_value_usd(&self) -> Notional {
        self.minimum_trade_value_usd
    }
    /// Minimum order quantity, explicitly measured in contracts.
    pub const fn minimum_quantity_contracts(&self) -> MinimumQuantity {
        self.minimum_quantity_contracts
    }
    /// Original numeric provider status.
    pub const fn provider_status(&self) -> i64 {
        self.provider_status
    }
    /// Conservative normalized status; undocumented values remain unknown.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Listing timestamp, when supplied by the provider.
    pub const fn listed_at(&self) -> Option<MarketTimestamp> {
        self.listed_at
    }
}

/// Errors returned while parsing BingX Coin-M public metadata.
#[derive(Debug, Error)]
pub enum BingxCoinmParseError {
    /// The response JSON is malformed.
    #[error("invalid BingX Coin-M JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is absent or has an unsupported JSON type.
    #[error("missing or invalid BingX Coin-M field `{0}`")]
    MissingField(&'static str),
    /// BingX returned a non-success API response.
    #[error("BingX Coin-M API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// A provider symbol occurs more than once.
    #[error("BingX Coin-M response contains duplicate symbol `{0}`")]
    DuplicateSymbol(String),
    /// A provider value cannot be represented by its corresponding domain type.
    #[error("invalid BingX Coin-M field `{field}` value `{value}`")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original value rejected by the parser.
        value: String,
    },
}

fn response_code(value: &Value) -> Result<String, BingxCoinmParseError> {
    match value.get("code") {
        Some(Value::String(raw)) => Ok(raw.clone()),
        Some(Value::Number(raw)) => Ok(raw.to_string()),
        _ => Err(BingxCoinmParseError::MissingField("code")),
    }
}

fn string_field<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BingxCoinmParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BingxCoinmParseError::MissingField(field))
}

fn integer_field(value: &Value, field: &'static str) -> Result<i64, BingxCoinmParseError> {
    match value.get(field) {
        Some(Value::Number(raw)) => raw
            .as_i64()
            .ok_or(BingxCoinmParseError::MissingField(field)),
        Some(Value::String(raw)) => raw.parse().map_err(|_| invalid(field, raw)),
        _ => Err(BingxCoinmParseError::MissingField(field)),
    }
}

fn decimal_field<T: std::str::FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, BingxCoinmParseError> {
    let raw = match value.get(field) {
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(raw)) => raw.clone(),
        _ => return Err(BingxCoinmParseError::MissingField(field)),
    };
    raw.parse().map_err(|_| invalid(field, raw))
}

fn optional_timestamp(
    value: &Value,
    field: &'static str,
) -> Result<Option<MarketTimestamp>, BingxCoinmParseError> {
    let Some(raw) = value.get(field) else {
        return Ok(None);
    };
    if raw.is_null() {
        return Ok(None);
    }
    let milliseconds = match raw {
        Value::Number(number) => number
            .as_i64()
            .ok_or(BingxCoinmParseError::MissingField(field))?,
        Value::String(text) => text.parse().map_err(|_| invalid(field, text))?,
        _ => return Err(BingxCoinmParseError::MissingField(field)),
    };
    if milliseconds < 0 {
        return Err(invalid(field, milliseconds));
    }
    if milliseconds == 0 {
        return Ok(None);
    }
    MarketTimestamp::from_unix_nanoseconds(i128::from(milliseconds) * 1_000_000)
        .map(Some)
        .map_err(|_| invalid(field, milliseconds))
}

fn normalize_status(status: i64) -> TradingStatus {
    match status {
        1 => TradingStatus::Trading,
        _ => TradingStatus::Unknown,
    }
}

fn invalid(field: &'static str, value: impl ToString) -> BingxCoinmParseError {
    BingxCoinmParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
