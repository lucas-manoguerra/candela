//! Binance Spot `exchangeInfo` normalization.
//!
//! This module parses metadata only. Canonical asset/instrument identity resolution is an
//! application concern because the Spot endpoint exposes ticker codes, not Candela's stable IDs.

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{MinimumQuantity, PriceIncrement, QuantityIncrement, TradingStatus},
    market::AssetCode,
    market_data::{Notional, Price, Volume},
};
use serde_json::Value;
use thiserror::Error;

/// Parsed Binance Spot exchange metadata response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinanceSpotExchangeInfo {
    symbols: Vec<BinanceSpotInstrument>,
}

impl BinanceSpotExchangeInfo {
    /// Parses a complete Binance Spot `GET /api/v3/exchangeInfo` JSON response.
    pub fn parse(json: &str) -> Result<Self, BinanceSpotParseError> {
        let root: Value = serde_json::from_str(json)?;
        let symbols = root
            .get("symbols")
            .and_then(Value::as_array)
            .ok_or(BinanceSpotParseError::MissingField("symbols"))?;

        let mut seen_symbols: BTreeSet<candela_domain::instrument::Symbol> = BTreeSet::new();
        let mut parsed = Vec::with_capacity(symbols.len());
        for symbol in symbols {
            let parsed_symbol = BinanceSpotInstrument::parse(symbol)?;
            if !seen_symbols.insert(parsed_symbol.symbol.clone()) {
                return Err(BinanceSpotParseError::DuplicateSymbol(
                    parsed_symbol.symbol.to_string(),
                ));
            }
            parsed.push(parsed_symbol);
        }

        Ok(Self { symbols: parsed })
    }

    /// Returns all parsed Spot symbols in provider response order.
    pub fn symbols(&self) -> &[BinanceSpotInstrument] {
        &self.symbols
    }
}

/// Exact Spot metadata for one Binance symbol.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinanceSpotInstrument {
    symbol: candela_domain::instrument::Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    provider_status: String,
    status: TradingStatus,
    spot_trading_allowed: bool,
    price_filter: Option<BinancePriceFilter>,
    lot_size: Option<BinanceLotSizeFilter>,
    market_lot_size: Option<BinanceLotSizeFilter>,
    notional_filters: Vec<BinanceNotionalFilter>,
}

impl BinanceSpotInstrument {
    fn parse(value: &Value) -> Result<Self, BinanceSpotParseError> {
        let symbol = field_str(value, "symbol")?;
        let base_asset_raw = field_str(value, "baseAsset")?;
        let quote_asset_raw = field_str(value, "quoteAsset")?;
        let provider_status = field_str(value, "status")?.to_owned();
        let spot_trading_allowed = value
            .get("isSpotTradingAllowed")
            .and_then(Value::as_bool)
            .ok_or(BinanceSpotParseError::MissingField("isSpotTradingAllowed"))?;
        let filters = value
            .get("filters")
            .and_then(Value::as_array)
            .ok_or(BinanceSpotParseError::MissingField("filters"))?;

        let price_filter = unique_filter(filters, "PRICE_FILTER")?
            .map(BinancePriceFilter::parse)
            .transpose()?;
        let lot_size = unique_filter(filters, "LOT_SIZE")?
            .map(|filter| BinanceLotSizeFilter::parse(filter, true))
            .transpose()?;
        let market_lot_size = unique_filter(filters, "MARKET_LOT_SIZE")?;
        let mut notional_filters = Vec::new();
        if let Some(filter) = unique_filter(filters, "MIN_NOTIONAL")? {
            notional_filters.push(BinanceNotionalFilter::parse_min_notional(filter)?);
        }
        if let Some(filter) = unique_filter(filters, "NOTIONAL")? {
            notional_filters.push(BinanceNotionalFilter::parse_notional(filter)?);
        }

        Ok(Self {
            symbol: candela_domain::instrument::Symbol::new(symbol)
                .map_err(|_| invalid("symbol", symbol))?,
            base_asset: AssetCode::new(base_asset_raw)
                .map_err(|_| invalid("baseAsset", base_asset_raw))?,
            quote_asset: AssetCode::new(quote_asset_raw)
                .map_err(|_| invalid("quoteAsset", quote_asset_raw))?,
            status: normalize_status(&provider_status, spot_trading_allowed),
            provider_status,
            spot_trading_allowed,
            price_filter,
            lot_size,
            market_lot_size: market_lot_size
                .map(|filter| BinanceLotSizeFilter::parse(filter, false))
                .transpose()?,
            notional_filters,
        })
    }

    /// Returns the exact exchange symbol.
    pub fn symbol(&self) -> &candela_domain::instrument::Symbol {
        &self.symbol
    }
    /// Returns the base asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// Returns the quote asset ticker.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
    /// Returns the raw provider status for diagnostics and future remapping.
    pub fn provider_status(&self) -> &str {
        &self.provider_status
    }
    /// Returns the conservative normalized lifecycle status.
    pub fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns Binance's explicit Spot-trading permission flag.
    pub fn spot_trading_allowed(&self) -> bool {
        self.spot_trading_allowed
    }
    /// Returns the exact price filter, including enabled bounds and tick size.
    pub fn price_filter(&self) -> Option<&BinancePriceFilter> {
        self.price_filter.as_ref()
    }
    /// Returns the standard order lot-size filter.
    pub fn lot_size(&self) -> Option<&BinanceLotSizeFilter> {
        self.lot_size.as_ref()
    }
    /// Returns the separate market-order lot-size filter, when supplied.
    pub fn market_lot_size(&self) -> Option<&BinanceLotSizeFilter> {
        self.market_lot_size.as_ref()
    }
    /// Returns all minimum/maximum notional filters without collapsing their order-type flags.
    pub fn notional_filters(&self) -> &[BinanceNotionalFilter] {
        &self.notional_filters
    }
    /// Returns the quote asset used to denominate Binance Spot notional filters.
    pub fn notional_asset(&self) -> &AssetCode {
        &self.quote_asset
    }

    /// Returns the domain quantity increment for standard Spot orders.
    pub fn quantity_increment(&self) -> Option<QuantityIncrement> {
        self.lot_size.as_ref().and_then(|filter| filter.step_size)
    }
    /// Returns the domain minimum quantity for standard Spot orders.
    pub fn minimum_quantity(&self) -> Option<MinimumQuantity> {
        self.lot_size.map(|filter| filter.minimum_quantity)
    }
    /// Returns the domain price increment.
    pub fn price_increment(&self) -> Option<PriceIncrement> {
        self.price_filter.map(|filter| filter.tick_size)
    }
}

/// Binance `PRICE_FILTER` with zero-valued disabled bounds represented as `None`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinancePriceFilter {
    /// Enabled minimum price, if any.
    pub minimum_price: Option<Price>,
    /// Enabled maximum price, if any.
    pub maximum_price: Option<Price>,
    /// Positive price tick size.
    pub tick_size: PriceIncrement,
}

impl BinancePriceFilter {
    fn parse(value: &Value) -> Result<Self, BinanceSpotParseError> {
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
            tick_size: PriceIncrement::new(tick).map_err(|_| invalid("tickSize", tick))?,
        })
    }
}

/// Binance `LOT_SIZE` or `MARKET_LOT_SIZE` constraints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinanceLotSizeFilter {
    /// Minimum accepted quantity.
    pub minimum_quantity: MinimumQuantity,
    /// Maximum accepted quantity; zero means disabled.
    pub maximum_quantity: Option<Volume>,
    /// Quantity step. The standard `LOT_SIZE` step must be positive.
    pub step_size: Option<QuantityIncrement>,
}

impl BinanceLotSizeFilter {
    fn parse(value: &Value, require_positive_step: bool) -> Result<Self, BinanceSpotParseError> {
        let minimum = decimal_field::<Volume>(value, "minQty")?;
        let maximum = decimal_field::<Volume>(value, "maxQty")?;
        let step = decimal_field::<Volume>(value, "stepSize")?;
        let step_size = if step.is_zero() {
            None
        } else {
            Some(QuantityIncrement::new(step).map_err(|_| invalid("stepSize", step))?)
        };
        if require_positive_step && step_size.is_none() {
            return Err(invalid("stepSize", step));
        }
        Ok(Self {
            minimum_quantity: MinimumQuantity::new(minimum),
            maximum_quantity: (!maximum.is_zero()).then_some(maximum),
            step_size,
        })
    }
}

/// Identifies which Binance Spot notional rule supplied a threshold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BinanceNotionalFilterKind {
    /// Legacy `MIN_NOTIONAL` filter.
    MinNotional,
    /// Range-based `NOTIONAL` filter.
    Notional,
}

/// Notional threshold metadata retained with Binance's market-order applicability semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinanceNotionalFilter {
    /// Exact Binance filter kind.
    pub kind: BinanceNotionalFilterKind,
    /// Minimum notional, when the filter supplies one.
    pub minimum: Option<Notional>,
    /// Maximum notional, when the filter supplies one.
    pub maximum: Option<Notional>,
    /// Whether the minimum applies to market orders.
    pub minimum_applies_to_market: bool,
    /// Whether the maximum applies to market orders.
    pub maximum_applies_to_market: bool,
}

impl BinanceNotionalFilter {
    fn parse_min_notional(value: &Value) -> Result<Self, BinanceSpotParseError> {
        Ok(Self {
            kind: BinanceNotionalFilterKind::MinNotional,
            minimum: Some(decimal_field(value, "minNotional")?),
            maximum: None,
            minimum_applies_to_market: bool_field(value, "applyToMarket")?,
            maximum_applies_to_market: false,
        })
    }

    fn parse_notional(value: &Value) -> Result<Self, BinanceSpotParseError> {
        let minimum = optional_decimal_field(value, "minNotional")?;
        let maximum = optional_decimal_field(value, "maxNotional")?;
        Ok(Self {
            kind: BinanceNotionalFilterKind::Notional,
            minimum,
            maximum,
            minimum_applies_to_market: bool_field(value, "applyMinToMarket")?,
            maximum_applies_to_market: bool_field(value, "applyMaxToMarket")?,
        })
    }
}

/// Errors returned while parsing or validating Binance Spot exchange metadata.
#[derive(Debug, Error)]
pub enum BinanceSpotParseError {
    /// The JSON response is malformed.
    #[error("invalid Binance Spot JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required response field is absent or has the wrong JSON type.
    #[error("missing or invalid Binance field `{0}`")]
    MissingField(&'static str),
    /// A filter type appears more than once for one symbol.
    #[error("Binance symbol contains duplicate `{0}` filters")]
    DuplicateFilter(&'static str),
    /// A symbol is repeated in one exchangeInfo response.
    #[error("Binance exchangeInfo contains duplicate symbol `{0}`")]
    DuplicateSymbol(String),
    /// A field cannot be represented by the corresponding domain value.
    #[error("invalid Binance field `{field}` value `{value}`")]
    InvalidValue {
        /// Name of the Binance field that failed validation.
        field: &'static str,
        /// Original or formatted value rejected by the parser.
        value: String,
    },
}

fn normalize_status(status: &str, spot_allowed: bool) -> TradingStatus {
    if !spot_allowed {
        return TradingStatus::Suspended;
    }
    match status {
        "TRADING" => TradingStatus::Trading,
        "PRE_TRADING" => TradingStatus::PreLaunch,
        "HALT" | "BREAK" | "POST_TRADING" | "AUCTION_MATCH" | "CANCEL_ONLY" => {
            TradingStatus::Suspended
        }
        _ => TradingStatus::Unknown,
    }
}

fn unique_filter<'a>(
    filters: &'a [Value],
    kind: &'static str,
) -> Result<Option<&'a Value>, BinanceSpotParseError> {
    let mut matches = filters
        .iter()
        .filter(|filter| filter.get("filterType").and_then(Value::as_str) == Some(kind));
    let first = matches.next();
    if matches.next().is_some() {
        return Err(BinanceSpotParseError::DuplicateFilter(kind));
    }
    Ok(first)
}

fn field_str<'a>(value: &'a Value, field: &'static str) -> Result<&'a str, BinanceSpotParseError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(BinanceSpotParseError::MissingField(field))
}

fn bool_field(value: &Value, field: &'static str) -> Result<bool, BinanceSpotParseError> {
    value
        .get(field)
        .and_then(Value::as_bool)
        .ok_or(BinanceSpotParseError::MissingField(field))
}

fn decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<T, BinanceSpotParseError> {
    parse_field(field_str(value, field)?, field)
}

fn optional_decimal_field<T: FromStr>(
    value: &Value,
    field: &'static str,
) -> Result<Option<T>, BinanceSpotParseError> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => parse_field(raw, field).map(Some),
        _ => Err(BinanceSpotParseError::MissingField(field)),
    }
}

fn parse_field<T: FromStr>(raw: &str, field: &'static str) -> Result<T, BinanceSpotParseError> {
    raw.parse().map_err(|_| invalid(field, raw))
}

fn invalid(field: &'static str, value: impl ToString) -> BinanceSpotParseError {
    BinanceSpotParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
