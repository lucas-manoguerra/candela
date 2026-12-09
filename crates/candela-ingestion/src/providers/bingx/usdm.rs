//! BingX USDⓢ-M perpetual contract metadata normalization.
//!
//! Contract specifications and the separate trading-rules endpoint are parsed
//! independently. Transport, authentication, and canonical identity resolution
//! remain outside this provider adapter.

use std::collections::BTreeSet;

use candela_domain::{
    instrument::{MinimumQuantity, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{Notional, Volume},
};
use serde_json::Value;

mod parse;
pub mod trading_rules;
pub use parse::BingxUsdmParseError;
use parse::{
    decimal_field, integer_field, invalid, normalize_status, optional_bool_field,
    optional_decimal_text, optional_timestamp, response_code, string_field,
};

/// Parsed BingX `GET /openApi/swap/v2/quote/contracts` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BingxUsdmContracts {
    contracts: Vec<BingxUsdmContract>,
}

impl BingxUsdmContracts {
    /// Parses the complete public USDⓢ-M perpetual contracts response.
    pub fn parse(json: &str) -> Result<Self, BingxUsdmParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = response_code(&root)?;
        if code != "0" {
            return Err(BingxUsdmParseError::ApiError {
                code,
                message: string_field(&root, "msg")?.to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(Value::as_array)
            .ok_or(BingxUsdmParseError::MissingField("data"))?;
        let mut ids = BTreeSet::new();
        let mut symbols = BTreeSet::new();
        let mut contracts = Vec::with_capacity(values.len());
        for value in values {
            let contract = BingxUsdmContract::parse(value)?;
            if !ids.insert(contract.contract_id.clone()) {
                return Err(BingxUsdmParseError::DuplicateContractId(
                    contract.contract_id.clone(),
                ));
            }
            if !symbols.insert(contract.symbol.clone()) {
                return Err(BingxUsdmParseError::DuplicateSymbol(
                    contract.symbol.to_string(),
                ));
            }
            contracts.push(contract);
        }
        Ok(Self { contracts })
    }

    /// Returns contracts in provider response order.
    pub fn contracts(&self) -> &[BingxUsdmContract] {
        &self.contracts
    }
}

/// Exact provider metadata for one BingX USDⓢ-M perpetual contract.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BingxUsdmContract {
    contract_id: String,
    symbol: Symbol,
    base_asset: AssetCode,
    settlement_asset: AssetCode,
    provider_contract_size: String,
    quantity_precision: u32,
    price_precision: u32,
    deprecated_fee_rate: Option<String>,
    maker_fee_rate: Option<String>,
    taker_fee_rate: Option<String>,
    deprecated_trade_min_limit: Option<String>,
    minimum_quantity: MinimumQuantity,
    minimum_notional: Notional,
    maximum_long_leverage: Option<u32>,
    maximum_short_leverage: Option<u32>,
    provider_status: i64,
    status: TradingStatus,
    api_state_open: Option<bool>,
    api_state_close: Option<bool>,
    broker_state: Option<bool>,
    ensure_trigger: Option<bool>,
    trigger_fee_rate: Option<String>,
    launch_at_ms: Option<u64>,
    maintenance_at_ms: Option<u64>,
    offline_at_ms: Option<u64>,
    display_name: Option<String>,
}

impl BingxUsdmContract {
    fn parse(value: &Value) -> Result<Self, BingxUsdmParseError> {
        let raw_symbol = string_field(value, "symbol")?;
        let raw_base = string_field(value, "asset")?;
        let raw_settlement = string_field(value, "currency")?;
        let provider_status = integer_field(value, "status")?;
        let provider_contract_size = decimal_field::<Volume>(value, "size")?;
        if provider_contract_size.is_zero() {
            return Err(invalid("size", provider_contract_size));
        }

        Ok(Self {
            contract_id: string_field(value, "contractId")?.to_owned(),
            symbol: Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?,
            base_asset: AssetCode::new(raw_base).map_err(|_| invalid("asset", raw_base))?,
            settlement_asset: AssetCode::new(raw_settlement)
                .map_err(|_| invalid("currency", raw_settlement))?,
            provider_contract_size: decimal_field::<String>(value, "size")?,
            quantity_precision: precision_field(value, "quantityPrecision")?,
            price_precision: precision_field(value, "pricePrecision")?,
            deprecated_fee_rate: optional_decimal_text(value, "feeRate")?,
            maker_fee_rate: optional_decimal_text(value, "makerFeeRate")?,
            taker_fee_rate: optional_decimal_text(value, "takerFeeRate")?,
            deprecated_trade_min_limit: optional_decimal_text(value, "tradeMinLimit")?,
            minimum_quantity: MinimumQuantity::new(decimal_field(value, "tradeMinQuantity")?),
            minimum_notional: decimal_field(value, "tradeMinUSDT")?,
            maximum_long_leverage: optional_u32_field(value, "maxLongLeverage")?,
            maximum_short_leverage: optional_u32_field(value, "maxShortLeverage")?,
            status: normalize_status(provider_status),
            provider_status,
            api_state_open: optional_bool_field(value, "apiStateOpen")?,
            api_state_close: optional_bool_field(value, "apiStateClose")?,
            broker_state: optional_bool_field(value, "brokerState")?,
            ensure_trigger: optional_bool_field(value, "ensureTrigger")?,
            trigger_fee_rate: optional_decimal_text(value, "triggerFeeRate")?,
            launch_at_ms: optional_timestamp(value, "launchTime")?,
            maintenance_at_ms: optional_timestamp(value, "maintainTime")?,
            offline_at_ms: optional_timestamp(value, "offTime")?,
            display_name: optional_string_field(value, "displayName")?,
        })
    }

    /// Returns the provider contract identifier.
    pub fn contract_id(&self) -> &str {
        &self.contract_id
    }
    /// Returns the exact provider symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the provider base-asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// Returns the provider settlement currency.
    pub fn settlement_asset(&self) -> &AssetCode {
        &self.settlement_asset
    }
    /// Returns the exact provider `size` value without interpreting its unit.
    pub fn provider_contract_size(&self) -> &str {
        &self.provider_contract_size
    }
    /// Returns the number of decimal places accepted for order quantity.
    ///
    /// This precision is not a quantity step size.
    pub const fn quantity_precision(&self) -> u32 {
        self.quantity_precision
    }
    /// Returns the number of decimal places accepted for price.
    ///
    /// This precision is not a price tick size.
    pub const fn price_precision(&self) -> u32 {
        self.price_precision
    }
    /// Returns the deprecated provider fee rate, if supplied.
    pub fn deprecated_fee_rate(&self) -> Option<&str> {
        self.deprecated_fee_rate.as_deref()
    }
    /// Returns the maker fee rate as exact provider decimal text.
    pub fn maker_fee_rate(&self) -> Option<&str> {
        self.maker_fee_rate.as_deref()
    }
    /// Returns the taker fee rate as exact provider decimal text.
    pub fn taker_fee_rate(&self) -> Option<&str> {
        self.taker_fee_rate.as_deref()
    }
    /// Returns the deprecated minimum limit field without assigning new semantics.
    pub fn deprecated_trade_min_limit(&self) -> Option<&str> {
        self.deprecated_trade_min_limit.as_deref()
    }
    /// Returns the minimum order quantity in base-asset units.
    pub const fn minimum_quantity(&self) -> MinimumQuantity {
        self.minimum_quantity
    }
    /// Returns the minimum order notional in USDT.
    pub const fn minimum_notional(&self) -> Notional {
        self.minimum_notional
    }
    /// Returns the maximum exchange-defined long leverage, when supplied.
    pub const fn maximum_long_leverage(&self) -> Option<u32> {
        self.maximum_long_leverage
    }
    /// Returns the maximum exchange-defined short leverage, when supplied.
    pub const fn maximum_short_leverage(&self) -> Option<u32> {
        self.maximum_short_leverage
    }
    /// Returns the original numeric provider status.
    pub const fn provider_status(&self) -> i64 {
        self.provider_status
    }
    /// Returns the conservative normalized trading status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns whether API open-position actions are enabled, when reported.
    pub const fn api_state_open(&self) -> Option<bool> {
        self.api_state_open
    }
    /// Returns whether API close-position actions are enabled, when reported.
    pub const fn api_state_close(&self) -> Option<bool> {
        self.api_state_close
    }
    /// Returns the provider broker status, when reported.
    pub const fn broker_state(&self) -> Option<bool> {
        self.broker_state
    }
    /// Returns whether trigger orders are supported, when reported.
    pub const fn ensure_trigger(&self) -> Option<bool> {
        self.ensure_trigger
    }
    /// Returns the trigger fee rate as exact provider decimal text.
    pub fn trigger_fee_rate(&self) -> Option<&str> {
        self.trigger_fee_rate.as_deref()
    }
    /// Returns the listing launch timestamp in Unix milliseconds.
    pub const fn launch_at_ms(&self) -> Option<u64> {
        self.launch_at_ms
    }
    /// Returns the maintenance timestamp in Unix milliseconds.
    pub const fn maintenance_at_ms(&self) -> Option<u64> {
        self.maintenance_at_ms
    }
    /// Returns the offline timestamp in Unix milliseconds.
    pub const fn offline_at_ms(&self) -> Option<u64> {
        self.offline_at_ms
    }
    /// Returns the provider display name, when supplied.
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }
}

fn precision_field(value: &Value, field: &'static str) -> Result<u32, BingxUsdmParseError> {
    let raw = integer_field(value, field)?;
    u32::try_from(raw).map_err(|_| invalid(field, raw))
}

fn optional_u32_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<u32>, BingxUsdmParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        _ => {
            let raw = integer_field(value, field)?;
            u32::try_from(raw)
                .map(Some)
                .map_err(|_| invalid(field, raw))
        }
    }
}

fn optional_string_field(
    value: &Value,
    field: &'static str,
) -> Result<Option<String>, BingxUsdmParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => Ok(Some(raw.clone())),
        _ => Err(BingxUsdmParseError::MissingField(field)),
    }
}
