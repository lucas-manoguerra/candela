//! Binance USD-M Futures `exchangeInfo` normalization.
//!
//! This parser preserves provider metadata and exact filters. Canonical asset and
//! derivative identity resolution remains an application concern.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{MinimumQuantity, PriceIncrement, QuantityIncrement, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Notional, Price, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed Binance USD-M Futures `GET /fapi/v1/exchangeInfo` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinanceUmFuturesExchangeInfo {
    symbols: Vec<BinanceUmFuturesInstrument>,
}

impl BinanceUmFuturesExchangeInfo {
    /// Parses a complete Binance USD-M Futures exchange information response.
    pub fn parse(json: &str) -> Result<Self, BinanceUmFuturesParseError> {
        let root: Value = serde_json::from_str(json)?;
        let symbols = root
            .get("symbols")
            .and_then(Value::as_array)
            .ok_or(BinanceUmFuturesParseError::MissingField("symbols"))?;
        let mut seen = BTreeSet::new();
        let mut parsed = Vec::with_capacity(symbols.len());
        for value in symbols {
            let instrument = BinanceUmFuturesInstrument::parse(value)?;
            if !seen.insert(instrument.symbol.clone()) {
                return Err(BinanceUmFuturesParseError::DuplicateSymbol(
                    instrument.symbol.to_string(),
                ));
            }
            parsed.push(instrument);
        }
        Ok(Self { symbols: parsed })
    }

    /// Returns parsed symbols in provider response order.
    pub fn symbols(&self) -> &[BinanceUmFuturesInstrument] {
        &self.symbols
    }
}

/// Normalized metadata for one Binance USD-M Futures symbol.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinanceUmFuturesInstrument {
    symbol: candela_domain::instrument::Symbol,
    pair: candela_domain::instrument::Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    margin_asset: AssetCode,
    provider_contract_type: String,
    contract_kind: Option<BinanceUmContractKind>,
    delivery_date: Option<MarketTimestamp>,
    onboard_date: Option<MarketTimestamp>,
    provider_status: String,
    status: TradingStatus,
    price_filter: Option<BinanceUmPriceFilter>,
    lot_size: Option<BinanceUmLotSizeFilter>,
    market_lot_size: Option<BinanceUmLotSizeFilter>,
    minimum_notional: Option<Notional>,
}

impl BinanceUmFuturesInstrument {
    fn parse(value: &Value) -> Result<Self, BinanceUmFuturesParseError> {
        let raw_symbol = field_str(value, "symbol")?;
        let raw_pair = field_str(value, "pair")?;
        let raw_contract_type = field_str(value, "contractType")?;
        let delivery_date_ms = integer_field(value, "deliveryDate")?;
        let contract_kind = parse_contract_kind(raw_contract_type, delivery_date_ms)?;
        let filters = value
            .get("filters")
            .and_then(Value::as_array)
            .ok_or(BinanceUmFuturesParseError::MissingField("filters"))?;
        let price_filter = unique_filter(filters, "PRICE_FILTER")?
            .map(BinanceUmPriceFilter::parse)
            .transpose()?;
        let lot_size = unique_filter(filters, "LOT_SIZE")?
            .map(BinanceUmLotSizeFilter::parse)
            .transpose()?;
        let market_lot_size = unique_filter(filters, "MARKET_LOT_SIZE")?
            .map(BinanceUmLotSizeFilter::parse)
            .transpose()?;
        let minimum_notional = unique_filter(filters, "MIN_NOTIONAL")?
            .map(|filter| decimal_field(filter, "notional"))
            .transpose()?;

        let raw_status = field_str(value, "status")?.to_owned();
        Ok(Self {
            symbol: candela_domain::instrument::Symbol::new(raw_symbol)
                .map_err(|_| invalid("symbol", raw_symbol))?,
            pair: candela_domain::instrument::Symbol::new(raw_pair)
                .map_err(|_| invalid("pair", raw_pair))?,
            base_asset: asset_code(value, "baseAsset")?,
            quote_asset: asset_code(value, "quoteAsset")?,
            margin_asset: asset_code(value, "marginAsset")?,
            provider_contract_type: raw_contract_type.to_owned(),
            contract_kind,
            delivery_date: match contract_kind {
                Some(BinanceUmContractKind::Perpetual) => None,
                _ => optional_timestamp(value, "deliveryDate")?,
            },
            onboard_date: optional_timestamp(value, "onboardDate")?,
            status: normalize_status(&raw_status),
            provider_status: raw_status,
            price_filter,
            lot_size,
            market_lot_size,
            minimum_notional,
        })
    }

    /// Returns the exact provider symbol.
    pub fn symbol(&self) -> &candela_domain::instrument::Symbol {
        &self.symbol
    }
    /// Returns the provider pair identifier, which may differ from the tradable symbol.
    pub fn pair(&self) -> &candela_domain::instrument::Symbol {
        &self.pair
    }
    /// Returns the base asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// Returns the quote asset ticker.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
    /// Returns the collateral/margin asset ticker.
    pub fn margin_asset(&self) -> &AssetCode {
        &self.margin_asset
    }
    /// Returns the raw provider contract type, including unrecognized future values.
    pub fn provider_contract_type(&self) -> &str {
        &self.provider_contract_type
    }
    /// Returns the normalized contract lifecycle when the provider value is recognized.
    pub fn contract_kind(&self) -> Option<&BinanceUmContractKind> {
        self.contract_kind.as_ref()
    }
    /// Returns the exact delivery instant when supplied as a valid timestamp.
    pub fn delivery_date(&self) -> Option<MarketTimestamp> {
        self.delivery_date
    }
    /// Returns the exact listing onboarding instant when supplied.
    pub fn onboard_date(&self) -> Option<MarketTimestamp> {
        self.onboard_date
    }
    /// Returns the raw provider status.
    pub fn provider_status(&self) -> &str {
        &self.provider_status
    }
    /// Returns the conservative normalized trading status.
    pub fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns the optional exact price filter.
    pub fn price_filter(&self) -> Option<&BinanceUmPriceFilter> {
        self.price_filter.as_ref()
    }
    /// Returns the optional standard order lot-size filter.
    pub fn lot_size(&self) -> Option<&BinanceUmLotSizeFilter> {
        self.lot_size.as_ref()
    }
    /// Returns the separate market-order lot-size filter.
    pub fn market_lot_size(&self) -> Option<&BinanceUmLotSizeFilter> {
        self.market_lot_size.as_ref()
    }
    /// Returns the optional minimum notional threshold.
    pub const fn minimum_notional(&self) -> Option<Notional> {
        self.minimum_notional
    }
    /// Returns the quote asset that denominates order notional values.
    ///
    /// Binance defines notional as price multiplied by quantity; for USD-M
    /// symbols this is denominated in the symbol's quote asset.
    pub fn notional_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
}

/// Recognized USD-M contract lifecycle values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BinanceUmContractKind {
    /// Contract without a scheduled expiry.
    Perpetual,
    /// Current calendar month delivery contract.
    CurrentMonth,
    /// Next calendar month delivery contract.
    NextMonth,
    /// Current quarter delivery contract.
    CurrentQuarter,
    /// Next quarter delivery contract.
    NextQuarter,
    /// Perpetual contract in its delivery or settlement phase.
    PerpetualDelivering,
}

/// Binance USD-M `PRICE_FILTER` with disabled zero bounds omitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinanceUmPriceFilter {
    /// Enabled minimum price.
    pub minimum_price: Option<Price>,
    /// Enabled maximum price.
    pub maximum_price: Option<Price>,
    /// Enabled positive tick size; zero-valued disabled filters are represented as `None`.
    pub tick_size: Option<PriceIncrement>,
}

impl BinanceUmPriceFilter {
    fn parse(value: &Value) -> Result<Self, BinanceUmFuturesParseError> {
        let minimum = decimal_field::<Price>(value, "minPrice")?;
        let maximum = decimal_field::<Price>(value, "maxPrice")?;
        let tick = decimal_field::<Price>(value, "tickSize")?;
        let zero = Price::from_str("0").expect("zero is a valid exact price");
        if minimum < zero || maximum < zero {
            return Err(invalid(
                "PRICE_FILTER bounds",
                format!("{minimum}/{maximum}"),
            ));
        }
        Ok(Self {
            minimum_price: (minimum > zero).then_some(minimum),
            maximum_price: (maximum > zero).then_some(maximum),
            tick_size: if tick == zero {
                None
            } else {
                Some(PriceIncrement::new(tick).map_err(|_| invalid("tickSize", tick))?)
            },
        })
    }
}

/// Binance USD-M lot-size constraints for limit or market orders.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinanceUmLotSizeFilter {
    /// Minimum quantity.
    pub minimum_quantity: MinimumQuantity,
    /// Maximum quantity; zero means disabled.
    pub maximum_quantity: Option<Volume>,
    /// Quantity step; zero means disabled.
    pub step_size: Option<QuantityIncrement>,
}

impl BinanceUmLotSizeFilter {
    fn parse(value: &Value) -> Result<Self, BinanceUmFuturesParseError> {
        let minimum = decimal_field::<Volume>(value, "minQty")?;
        let maximum = decimal_field::<Volume>(value, "maxQty")?;
        let step = decimal_field::<Volume>(value, "stepSize")?;
        Ok(Self {
            minimum_quantity: MinimumQuantity::new(minimum),
            maximum_quantity: (!maximum.is_zero()).then_some(maximum),
            step_size: if step.is_zero() {
                None
            } else {
                Some(QuantityIncrement::new(step).map_err(|_| invalid("stepSize", step))?)
            },
        })
    }
}

/// Errors returned while parsing Binance USD-M Futures exchange metadata.
#[derive(Debug, Error)]
pub enum BinanceUmFuturesParseError {
    /// The response JSON is malformed.
    #[error("invalid Binance USD-M Futures JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is absent or has an invalid JSON type.
    #[error("missing or invalid Binance USD-M field `{0}`")]
    MissingField(&'static str),
    /// A recognized filter occurs more than once for a symbol.
    #[error("Binance USD-M symbol contains duplicate `{0}` filters")]
    DuplicateFilter(&'static str),
    /// A symbol occurs more than once in the response.
    #[error("Binance USD-M response contains duplicate symbol `{0}`")]
    DuplicateSymbol(String),
    /// A field value cannot be represented by its domain type.
    #[error("invalid Binance USD-M field `{field}` value `{value}`")]
    InvalidValue {
        /// Binance field that failed validation.
        field: &'static str,
        /// Rejected provider value.
        value: String,
    },
}

fn parse_contract_kind(
    raw: &str,
    delivery_ms: i64,
) -> Result<Option<BinanceUmContractKind>, BinanceUmFuturesParseError> {
    let kind = match raw {
        "PERPETUAL" => Some(BinanceUmContractKind::Perpetual),
        "CURRENT_MONTH" => Some(BinanceUmContractKind::CurrentMonth),
        "NEXT_MONTH" => Some(BinanceUmContractKind::NextMonth),
        "CURRENT_QUARTER" => Some(BinanceUmContractKind::CurrentQuarter),
        "NEXT_QUARTER" => Some(BinanceUmContractKind::NextQuarter),
        "PERPETUAL_DELIVERING" => Some(BinanceUmContractKind::PerpetualDelivering),
        _ => None,
    };
    if kind.is_some_and(|value| value != BinanceUmContractKind::Perpetual) && delivery_ms <= 0 {
        return Err(invalid("deliveryDate", delivery_ms));
    }
    Ok(kind)
}

fn optional_timestamp(
    value: &Value,
    field: &'static str,
) -> Result<Option<MarketTimestamp>, BinanceUmFuturesParseError> {
    let Some(raw) = value.get(field) else {
        return Ok(None);
    };
    let Some(milliseconds) = raw.as_i64() else {
        return Err(BinanceUmFuturesParseError::MissingField(field));
    };
    if milliseconds == 0 {
        return Ok(None);
    }
    if milliseconds < 0 {
        return Err(invalid(field, milliseconds));
    }
    MarketTimestamp::from_unix_nanoseconds(i128::from(milliseconds) * 1_000_000)
        .map(Some)
        .map_err(|_| invalid(field, milliseconds))
}

fn normalize_status(raw: &str) -> TradingStatus {
    match raw {
        "TRADING" => TradingStatus::Trading,
        "PENDING_TRADING" => TradingStatus::PreLaunch,
        "PRE_DELIVERING" | "DELIVERING" | "PRE_SETTLE" | "SETTLING" => TradingStatus::Suspended,
        "DELIVERED" | "CLOSE" => TradingStatus::Delisted,
        _ => TradingStatus::Unknown,
    }
}

fn asset_code(value: &Value, field: &'static str) -> Result<AssetCode, BinanceUmFuturesParseError> {
    let raw = field_str(value, field)?;
    AssetCode::new(raw).map_err(|_| invalid(field, raw))
}

fn unique_filter<'a>(
    filters: &'a [Value],
    kind: &'static str,
) -> Result<Option<&'a Value>, BinanceUmFuturesParseError> {
    let mut found = filters
        .iter()
        .filter(|filter| filter.get("filterType").and_then(Value::as_str) == Some(kind));
    let first = found.next();
    if found.next().is_some() {
        return Err(BinanceUmFuturesParseError::DuplicateFilter(kind));
    }
    Ok(first)
}

fn field_str<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a str, BinanceUmFuturesParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BinanceUmFuturesParseError::MissingField(field))
}

fn integer_field(value: &Value, field: &'static str) -> Result<i64, BinanceUmFuturesParseError> {
    value
        .get(field)
        .and_then(Value::as_i64)
        .ok_or(BinanceUmFuturesParseError::MissingField(field))
}

fn decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, BinanceUmFuturesParseError> {
    let raw = field_str(value, field)?;
    raw.parse().map_err(|_| invalid(field, raw))
}

fn invalid(field: &'static str, value: impl ToString) -> BinanceUmFuturesParseError {
    BinanceUmFuturesParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
