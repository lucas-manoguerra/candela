//! OKX API v5 SWAP and FUTURES instrument metadata normalization.
//!
//! Parses public metadata only. Transport, account configuration, and canonical
//! asset/instrument identity resolution remain separate boundaries.

use std::collections::BTreeSet;

use candela_domain::{
    instrument::{
        ContractSize, MinimumQuantity, PriceIncrement, QuantityIncrement, Symbol, TradingStatus,
    },
    market::{AssetCode, ContractKind, DerivativeMarket, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Price, Volume},
};
use serde_json::Value;

mod parse;
pub use parse::OkxDerivativeParseError;
use parse::{
    asset_code, decimal_field, invalid, normalize_state, optional_bool,
    optional_milliseconds_timestamp, optional_nonnegative_decimal, optional_positive_decimal,
    string_field,
};

/// OKX derivative product selected by the public instruments endpoint.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum OkxDerivativeType {
    /// Perpetual swap contract.
    Swap,
    /// Expiry futures contract (including the provider's X-Perp variant).
    Futures,
}

/// Parsed OKX API v5 derivative instruments response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OkxDerivativeInstruments {
    instrument_type: OkxDerivativeType,
    instruments: Vec<OkxDerivativeInstrument>,
}

impl OkxDerivativeInstruments {
    /// Parses a complete response for the requested `SWAP` or `FUTURES` endpoint.
    pub fn parse(
        json: &str,
        instrument_type: OkxDerivativeType,
    ) -> Result<Self, OkxDerivativeParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = string_field(&root, "code")?;
        if code != "0" {
            return Err(OkxDerivativeParseError::ApiError {
                code: code.to_owned(),
                message: string_field(&root, "msg")?.to_owned(),
            });
        }
        let values = root
            .get("data")
            .and_then(Value::as_array)
            .ok_or(OkxDerivativeParseError::MissingField("data"))?;
        let mut seen = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let instrument = OkxDerivativeInstrument::parse(value, instrument_type)?;
            if !seen.insert(instrument.instrument_id.clone()) {
                return Err(OkxDerivativeParseError::DuplicateInstrument(
                    instrument.instrument_id.to_string(),
                ));
            }
            instruments.push(instrument);
        }
        Ok(Self {
            instrument_type,
            instruments,
        })
    }

    /// Returns the product type requested from OKX.
    pub const fn instrument_type(&self) -> OkxDerivativeType {
        self.instrument_type
    }

    /// Returns instruments in provider response order.
    pub fn instruments(&self) -> &[OkxDerivativeInstrument] {
        &self.instruments
    }
}

/// Exact OKX SWAP/FUTURES metadata for one provider instrument.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OkxDerivativeInstrument {
    instrument_type: OkxDerivativeType,
    instrument_id: Symbol,
    instrument_family: String,
    underlying: String,
    provider_contract_type: String,
    margin_model: Option<MarginModel>,
    settlement_asset: AssetCode,
    contract_value: ContractSize,
    contract_multiplier: Option<String>,
    maximum_leverage: Option<String>,
    daily_settlement_enabled: Option<bool>,
    contract_kind: ContractKind,
    provider_expiry_or_offline_time: Option<MarketTimestamp>,
    pre_market_switch_time: Option<MarketTimestamp>,
    provider_state: String,
    status: TradingStatus,
    rule_type: String,
    price_tick: PriceIncrement,
    quantity_step: QuantityIncrement,
    minimum_quantity: MinimumQuantity,
    maximum_limit_quantity: Option<Volume>,
    maximum_market_quantity: Option<Volume>,
    maximum_twap_quantity: Option<Volume>,
    maximum_iceberg_quantity: Option<Volume>,
    maximum_trigger_quantity: Option<Volume>,
    maximum_stop_quantity: Option<Volume>,
}

impl OkxDerivativeInstrument {
    fn parse(
        value: &Value,
        expected_type: OkxDerivativeType,
    ) -> Result<Self, OkxDerivativeParseError> {
        let raw_type = string_field(value, "instType")?;
        let expected = match expected_type {
            OkxDerivativeType::Swap => "SWAP",
            OkxDerivativeType::Futures => "FUTURES",
        };
        if raw_type != expected {
            return Err(invalid("instType", raw_type));
        }

        let raw_id = string_field(value, "instId")?;
        let raw_contract_type = string_field(value, "ctType")?.to_owned();
        let margin_model = match raw_contract_type.as_str() {
            "linear" => Some(MarginModel::Linear),
            "inverse" => Some(MarginModel::Inverse),
            _ => None,
        };
        let settlement_asset = asset_code(value, "settleCcy")?;
        let contract_value_amount = decimal_field::<Volume>(value, "ctVal")?;
        let contract_value_asset = asset_code(value, "ctValCcy")?;
        let contract_value = ContractSize::new(contract_value_amount, contract_value_asset)
            .map_err(|_| invalid("ctVal", contract_value_amount))?;
        let contract_multiplier = optional_positive_decimal(value, "ctMult")?;

        let rule_type = string_field(value, "ruleType")?.to_owned();
        let provider_expiry_or_offline_time = optional_milliseconds_timestamp(value, "expTime")?;
        let pre_market_switch_time = optional_milliseconds_timestamp(value, "preMktSwTime")?;
        let contract_kind = match expected_type {
            OkxDerivativeType::Swap => ContractKind::Perpetual,
            OkxDerivativeType::Futures
                if rule_type == "xperp"
                    || (rule_type == "pre_market" && pre_market_switch_time.is_some()) =>
            {
                ContractKind::Perpetual
            }
            OkxDerivativeType::Futures => ContractKind::DatedFuture {
                expiry: provider_expiry_or_offline_time
                    .ok_or(OkxDerivativeParseError::MissingDatedExpiry)?,
            },
        };

        let tick = decimal_field::<Price>(value, "tickSz")?;
        let step = decimal_field::<Volume>(value, "lotSz")?;
        let minimum = decimal_field::<Volume>(value, "minSz")?;
        let raw_state = string_field(value, "state")?.to_owned();

        Ok(Self {
            instrument_type: expected_type,
            instrument_id: Symbol::new(raw_id).map_err(|_| invalid("instId", raw_id))?,
            instrument_family: string_field(value, "instFamily")?.to_owned(),
            underlying: string_field(value, "uly")?.to_owned(),
            provider_contract_type: raw_contract_type,
            margin_model,
            settlement_asset,
            contract_value,
            contract_multiplier,
            maximum_leverage: optional_positive_decimal(value, "lever")?,
            daily_settlement_enabled: optional_bool(value, "futureSettlement")?,
            contract_kind,
            provider_expiry_or_offline_time,
            pre_market_switch_time,
            status: normalize_state(&raw_state),
            provider_state: raw_state,
            rule_type,
            price_tick: PriceIncrement::new(tick).map_err(|_| invalid("tickSz", tick))?,
            quantity_step: QuantityIncrement::new(step).map_err(|_| invalid("lotSz", step))?,
            minimum_quantity: MinimumQuantity::new(minimum),
            maximum_limit_quantity: optional_nonnegative_decimal(value, "maxLmtSz")?,
            maximum_market_quantity: optional_nonnegative_decimal(value, "maxMktSz")?,
            maximum_twap_quantity: optional_nonnegative_decimal(value, "maxTwapSz")?,
            maximum_iceberg_quantity: optional_nonnegative_decimal(value, "maxIcebergSz")?,
            maximum_trigger_quantity: optional_nonnegative_decimal(value, "maxTriggerSz")?,
            maximum_stop_quantity: optional_nonnegative_decimal(value, "maxStopSz")?,
        })
    }

    /// Returns whether this is a SWAP or FUTURES listing.
    pub const fn instrument_type(&self) -> OkxDerivativeType {
        self.instrument_type
    }
    /// Returns the exact provider instrument identifier.
    pub fn instrument_id(&self) -> &Symbol {
        &self.instrument_id
    }
    /// Returns the provider instrument family identifier.
    pub fn instrument_family(&self) -> &str {
        &self.instrument_family
    }
    /// Returns the provider underlying identifier, without deriving canonical assets from it.
    pub fn underlying(&self) -> &str {
        &self.underlying
    }
    /// Returns the original provider contract type, including unknown future values.
    pub fn provider_contract_type(&self) -> &str {
        &self.provider_contract_type
    }
    /// Returns the normalized linear/inverse model when recognized.
    pub const fn margin_model(&self) -> Option<MarginModel> {
        self.margin_model
    }
    /// Returns the explicit settlement and margin currency reported by OKX.
    pub fn settlement_asset(&self) -> &AssetCode {
        &self.settlement_asset
    }
    /// Returns the exact face value of one contract in `ctValCcy`.
    pub fn contract_value(&self) -> &ContractSize {
        &self.contract_value
    }
    /// Returns the optional exact provider contract multiplier as its original decimal text.
    pub fn contract_multiplier(&self) -> Option<&str> {
        self.contract_multiplier.as_deref()
    }
    /// Returns the exchange-defined maximum leverage ceiling, when supplied.
    pub fn maximum_leverage(&self) -> Option<&str> {
        self.maximum_leverage.as_deref()
    }
    /// Returns whether daily settlement is enabled for cross-margin expiry futures, when supplied.
    pub const fn daily_settlement_enabled(&self) -> Option<bool> {
        self.daily_settlement_enabled
    }
    /// Returns the pre-market transition instant when OKX provides one.
    pub const fn pre_market_switch_time(&self) -> Option<MarketTimestamp> {
        self.pre_market_switch_time
    }
    /// Returns the normalized perpetual or dated-futures lifecycle.
    pub fn contract_kind(&self) -> &ContractKind {
        &self.contract_kind
    }
    /// Returns the raw provider `expTime`; for SWAP this is an offline timestamp, not expiry.
    pub const fn provider_expiry_or_offline_time(&self) -> Option<MarketTimestamp> {
        self.provider_expiry_or_offline_time
    }
    /// Returns normalized market product terms when OKX's contract type is recognized.
    pub fn market_product(&self) -> Option<MarketProduct> {
        self.margin_model.map(|model| {
            MarketProduct::Derivative(DerivativeMarket::new(
                self.contract_kind.clone(),
                model,
                self.settlement_asset.clone(),
                self.settlement_asset.clone(),
            ))
        })
    }
    /// Returns the original provider instrument state.
    pub fn provider_state(&self) -> &str {
        &self.provider_state
    }
    /// Returns the conservative normalized trading status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns the original trading rule type, such as `normal`, `pre_market`, or `xperp`.
    pub fn rule_type(&self) -> &str {
        &self.rule_type
    }
    /// Returns the exact minimum price increment.
    pub const fn price_tick(&self) -> PriceIncrement {
        self.price_tick
    }
    /// Returns the exact contract-count increment.
    pub const fn quantity_step(&self) -> QuantityIncrement {
        self.quantity_step
    }
    /// Returns the minimum order size in contracts.
    pub const fn minimum_quantity(&self) -> MinimumQuantity {
        self.minimum_quantity
    }
    /// Returns the maximum limit-order size in contracts.
    pub const fn maximum_limit_quantity(&self) -> Option<Volume> {
        self.maximum_limit_quantity
    }
    /// Returns the maximum market-order size in contracts.
    pub const fn maximum_market_quantity(&self) -> Option<Volume> {
        self.maximum_market_quantity
    }
    /// Returns the maximum TWAP order size in contracts.
    pub const fn maximum_twap_quantity(&self) -> Option<Volume> {
        self.maximum_twap_quantity
    }
    /// Returns the maximum iceberg order size in contracts.
    pub const fn maximum_iceberg_quantity(&self) -> Option<Volume> {
        self.maximum_iceberg_quantity
    }
    /// Returns the maximum trigger order size in contracts.
    pub const fn maximum_trigger_quantity(&self) -> Option<Volume> {
        self.maximum_trigger_quantity
    }
    /// Returns the maximum stop-market order size in contracts.
    pub const fn maximum_stop_quantity(&self) -> Option<Volume> {
        self.maximum_stop_quantity
    }
}
