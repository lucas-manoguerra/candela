//! Binance COIN-M Futures exchangeInfo metadata normalization.
use candela_domain::{
    instrument::{
        ContractSize, MinimumQuantity, PriceIncrement, QuantityIncrement, Symbol, TradingStatus,
    },
    market::AssetCode,
    market_data::{MarketTimestamp, Price, Volume},
};
use serde_json::Value;
use std::{collections::BTreeSet, str::FromStr};
use thiserror::Error;

/// Parsed Binance COIN-M exchange information.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinanceCoinmFuturesExchangeInfo {
    symbols: Vec<BinanceCoinmFuturesInstrument>,
}
impl BinanceCoinmFuturesExchangeInfo {
    /// Parses a complete exchangeInfo response.
    pub fn parse(json: &str) -> Result<Self, BinanceCoinmFuturesParseError> {
        let root: Value = serde_json::from_str(json)?;
        let values = root
            .get("symbols")
            .and_then(Value::as_array)
            .ok_or(BinanceCoinmFuturesParseError::MissingField("symbols"))?;
        let mut seen = BTreeSet::new();
        let mut symbols = Vec::with_capacity(values.len());
        for v in values {
            let item = BinanceCoinmFuturesInstrument::parse(v)?;
            if !seen.insert(item.symbol.clone()) {
                return Err(BinanceCoinmFuturesParseError::DuplicateSymbol(
                    item.symbol.to_string(),
                ));
            }
            symbols.push(item);
        }
        Ok(Self { symbols })
    }
    /// Returns symbols in provider order.
    pub fn symbols(&self) -> &[BinanceCoinmFuturesInstrument] {
        &self.symbols
    }
}

/// Normalized metadata for a COIN-M symbol.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinanceCoinmFuturesInstrument {
    symbol: Symbol,
    pair: Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    margin_asset: AssetCode,
    contract_type: String,
    contract_size: ContractSize,
    delivery_date: Option<MarketTimestamp>,
    onboard_date: Option<MarketTimestamp>,
    provider_status: String,
    status: TradingStatus,
    price_filter: Option<BinanceCoinmPriceFilter>,
    lot_size: Option<BinanceCoinmLotSizeFilter>,
    market_lot_size: Option<BinanceCoinmLotSizeFilter>,
}
impl BinanceCoinmFuturesInstrument {
    fn parse(v: &Value) -> Result<Self, BinanceCoinmFuturesParseError> {
        let raw_symbol = str_field(v, "symbol")?;
        let raw_pair = str_field(v, "pair")?;
        let contract_type = str_field(v, "contractType")?.to_owned();
        let quote_asset = asset(v, "quoteAsset")?;
        let size = int_field(v, "contractSize")?;
        if size <= 0 {
            return Err(invalid("contractSize", size));
        }
        let amount =
            Volume::from_str(&size.to_string()).map_err(|_| invalid("contractSize", size))?;
        let contract_size = ContractSize::new(amount, quote_asset.clone())
            .map_err(|_| invalid("contractSize", size))?;
        let filters = v
            .get("filters")
            .and_then(Value::as_array)
            .ok_or(BinanceCoinmFuturesParseError::MissingField("filters"))?;
        let price_filter = unique(filters, "PRICE_FILTER")?
            .map(BinanceCoinmPriceFilter::parse)
            .transpose()?;
        let lot_size = unique(filters, "LOT_SIZE")?
            .map(BinanceCoinmLotSizeFilter::parse)
            .transpose()?;
        let market_lot_size = unique(filters, "MARKET_LOT_SIZE")?
            .map(BinanceCoinmLotSizeFilter::parse)
            .transpose()?;
        let provider_status = str_field(v, "contractStatus")?.to_owned();
        let delivery_ms = int_field(v, "deliveryDate")?;
        if delivery_ms < 0 {
            return Err(invalid("deliveryDate", delivery_ms));
        }
        if matches!(contract_type.as_str(), "CURRENT_QUARTER" | "NEXT_QUARTER") && delivery_ms == 0
        {
            return Err(invalid("deliveryDate", delivery_ms));
        }
        let delivery_date = if contract_type == "PERPETUAL" || delivery_ms == 0 {
            None
        } else {
            Some(timestamp("deliveryDate", delivery_ms)?)
        };
        let onboard_ms = int_field(v, "onboardDate")?;
        if onboard_ms < 0 {
            return Err(invalid("onboardDate", onboard_ms));
        }
        let onboard_date = if onboard_ms == 0 {
            None
        } else {
            Some(timestamp("onboardDate", onboard_ms)?)
        };
        Ok(Self {
            symbol: Symbol::new(raw_symbol).map_err(|_| invalid("symbol", raw_symbol))?,
            pair: Symbol::new(raw_pair).map_err(|_| invalid("pair", raw_pair))?,
            base_asset: asset(v, "baseAsset")?,
            quote_asset,
            margin_asset: asset(v, "marginAsset")?,
            contract_type,
            contract_size,
            delivery_date,
            onboard_date,
            status: status(&provider_status),
            provider_status,
            price_filter,
            lot_size,
            market_lot_size,
        })
    }
    /// Exact provider symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Provider pair identifier.
    pub fn pair(&self) -> &Symbol {
        &self.pair
    }
    /// Base asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// Quote asset ticker.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
    /// Margin asset ticker.
    pub fn margin_asset(&self) -> &AssetCode {
        &self.margin_asset
    }
    /// Raw contract type.
    pub fn contract_type(&self) -> &str {
        &self.contract_type
    }
    /// Contract multiplier, explicitly denominated in the quote asset.
    pub fn contract_size(&self) -> &ContractSize {
        &self.contract_size
    }
    /// Delivery instant, if applicable.
    pub fn delivery_date(&self) -> Option<MarketTimestamp> {
        self.delivery_date
    }
    /// Listing onboarding instant.
    pub fn onboard_date(&self) -> Option<MarketTimestamp> {
        self.onboard_date
    }
    /// Raw provider status.
    pub fn provider_status(&self) -> &str {
        &self.provider_status
    }
    /// Conservative normalized status.
    pub fn status(&self) -> TradingStatus {
        self.status
    }
    /// Optional price filter.
    pub fn price_filter(&self) -> Option<&BinanceCoinmPriceFilter> {
        self.price_filter.as_ref()
    }
    /// Standard lot constraints; quantities count contracts.
    pub fn lot_size(&self) -> Option<&BinanceCoinmLotSizeFilter> {
        self.lot_size.as_ref()
    }
    /// Market-order lot constraints; quantities count contracts.
    pub fn market_lot_size(&self) -> Option<&BinanceCoinmLotSizeFilter> {
        self.market_lot_size.as_ref()
    }
}

/// COIN-M price constraints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinanceCoinmPriceFilter {
    /// Enabled minimum price.
    pub minimum_price: Option<Price>,
    /// Enabled maximum price.
    pub maximum_price: Option<Price>,
    /// Enabled tick size.
    pub tick_size: Option<PriceIncrement>,
}
impl BinanceCoinmPriceFilter {
    fn parse(v: &Value) -> Result<Self, BinanceCoinmFuturesParseError> {
        let min = decimal::<Price>(v, "minPrice")?;
        let max = decimal::<Price>(v, "maxPrice")?;
        let tick = decimal::<Price>(v, "tickSize")?;
        let zero = Price::from_str("0").expect("zero is valid");
        if min < zero || max < zero {
            return Err(invalid("PRICE_FILTER bounds", format!("{min}/{max}")));
        }
        Ok(Self {
            minimum_price: (min > zero).then_some(min),
            maximum_price: (max > zero).then_some(max),
            tick_size: if tick == zero {
                None
            } else {
                Some(PriceIncrement::new(tick).map_err(|_| invalid("tickSize", tick))?)
            },
        })
    }
}

/// COIN-M quantity constraints. Values count contracts, not base-asset units.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinanceCoinmLotSizeFilter {
    /// Minimum contract count.
    pub minimum_quantity: MinimumQuantity,
    /// Maximum contract count; zero disables the bound.
    pub maximum_quantity: Option<Volume>,
    /// Contract-count increment; zero disables the increment.
    pub step_size: Option<QuantityIncrement>,
}
impl BinanceCoinmLotSizeFilter {
    fn parse(v: &Value) -> Result<Self, BinanceCoinmFuturesParseError> {
        let min = decimal::<Volume>(v, "minQty")?;
        let max = decimal::<Volume>(v, "maxQty")?;
        let step = decimal::<Volume>(v, "stepSize")?;
        let zero = Volume::from_str("0").expect("zero is valid");
        if min < zero || max < zero {
            return Err(invalid("LOT_SIZE bounds", format!("{min}/{max}")));
        }
        Ok(Self {
            minimum_quantity: MinimumQuantity::new(min),
            maximum_quantity: (!max.is_zero()).then_some(max),
            step_size: if step.is_zero() {
                None
            } else {
                Some(QuantityIncrement::new(step).map_err(|_| invalid("stepSize", step))?)
            },
        })
    }
}

/// COIN-M metadata parsing error.
#[derive(Debug, Error)]
pub enum BinanceCoinmFuturesParseError {
    /// Invalid JSON.
    #[error("invalid Binance COIN-M JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Required field missing or has the wrong type.
    #[error("missing or invalid Binance COIN-M field {0}")]
    MissingField(&'static str),
    /// Duplicate recognized filter.
    #[error("duplicate Binance COIN-M filter {0}")]
    DuplicateFilter(&'static str),
    /// Duplicate symbol.
    #[error("duplicate Binance COIN-M symbol {0}")]
    DuplicateSymbol(String),
    /// Invalid field value.
    #[error("invalid Binance COIN-M field {field} value {value}")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Rejected provider value.
        value: String,
    },
}
fn status(raw: &str) -> TradingStatus {
    match raw {
        "TRADING" => TradingStatus::Trading,
        "PENDING_TRADING" => TradingStatus::PreLaunch,
        "PRE_DELIVERING" | "DELIVERING" | "PRE_SETTLE" | "SETTLING" => TradingStatus::Suspended,
        "DELIVERED" | "CLOSE" => TradingStatus::Delisted,
        _ => TradingStatus::Unknown,
    }
}
fn timestamp(
    field: &'static str,
    ms: i64,
) -> Result<MarketTimestamp, BinanceCoinmFuturesParseError> {
    if ms < 0 {
        return Err(invalid(field, ms));
    }
    MarketTimestamp::from_unix_nanoseconds(i128::from(ms) * 1_000_000)
        .map_err(|_| invalid(field, ms))
}
fn asset(v: &Value, field: &'static str) -> Result<AssetCode, BinanceCoinmFuturesParseError> {
    let raw = str_field(v, field)?;
    AssetCode::new(raw).map_err(|_| invalid(field, raw))
}
fn unique<'a>(
    fs: &'a [Value],
    kind: &'static str,
) -> Result<Option<&'a Value>, BinanceCoinmFuturesParseError> {
    let mut it = fs
        .iter()
        .filter(|f| f.get("filterType").and_then(Value::as_str) == Some(kind));
    let first = it.next();
    if it.next().is_some() {
        return Err(BinanceCoinmFuturesParseError::DuplicateFilter(kind));
    }
    Ok(first)
}
fn str_field<'a>(v: &'a Value, f: &'static str) -> Result<&'a str, BinanceCoinmFuturesParseError> {
    v.get(f)
        .and_then(Value::as_str)
        .ok_or(BinanceCoinmFuturesParseError::MissingField(f))
}
fn int_field(v: &Value, f: &'static str) -> Result<i64, BinanceCoinmFuturesParseError> {
    v.get(f)
        .and_then(Value::as_i64)
        .ok_or(BinanceCoinmFuturesParseError::MissingField(f))
}
fn decimal<T: FromStr>(v: &Value, f: &'static str) -> Result<T, BinanceCoinmFuturesParseError> {
    let raw = str_field(v, f)?;
    raw.parse().map_err(|_| invalid(f, raw))
}
fn invalid(f: &'static str, v: impl ToString) -> BinanceCoinmFuturesParseError {
    BinanceCoinmFuturesParseError::InvalidValue {
        field: f,
        value: v.to_string(),
    }
}
