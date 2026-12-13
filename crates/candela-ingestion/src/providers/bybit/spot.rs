//! Bybit V5 Spot instrument metadata normalization.
//! Parses provider metadata only; transport and canonical identity resolution remain separate.

#[path = "spot_parse.rs"]
mod parse;
use candela_domain::{
    instrument::{PriceIncrement, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{Notional, Price, Volume},
};
use parse::{
    decimal_field, invalid, object_field, optional_decimal, optional_decimal_text, optional_object,
    optional_scalar_text, optional_string, required_string, required_u64, scalar_text,
};
use serde_json::Value;
use std::collections::BTreeSet;
use thiserror::Error;

/// Parsed Bybit V5 Spot instruments response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitSpotInstruments {
    instruments: Vec<BybitSpotInstrument>,
    next_page_cursor: Option<String>,
}

impl BybitSpotInstruments {
    /// Parses a complete V5 instruments-info Spot response.
    pub fn parse(json: &str) -> Result<Self, BybitSpotParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code =
            scalar_text(&root, "retCode")?.ok_or(BybitSpotParseError::MissingField("retCode"))?;
        if code != "0" {
            return Err(BybitSpotParseError::ApiError {
                code,
                message: optional_string(&root, "retMsg")?.unwrap_or_default(),
            });
        }
        let result = object_field(&root, "result")?;
        if required_string(result, "category")? != "spot" {
            return Err(invalid(
                "result.category",
                required_string(result, "category")?,
            ));
        }
        let values = result
            .get("list")
            .and_then(Value::as_array)
            .ok_or(BybitSpotParseError::MissingField("result.list"))?;
        let mut symbols = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let item = BybitSpotInstrument::parse(value)?;
            if !symbols.insert(item.symbol.clone()) {
                return Err(BybitSpotParseError::DuplicateSymbol(
                    item.symbol.to_string(),
                ));
            }
            if !ids.insert(item.symbol_id) {
                return Err(BybitSpotParseError::DuplicateSymbolId(item.symbol_id));
            }
            instruments.push(item);
        }
        Ok(Self {
            instruments,
            // Spot does not currently support pagination; retain unexpected future cursors.
            next_page_cursor: optional_string(result, "nextPageCursor")?,
        })
    }

    /// Returns instruments in provider response order.
    pub fn instruments(&self) -> &[BybitSpotInstrument] {
        &self.instruments
    }
    /// Returns a cursor verbatim if the provider supplies one.
    pub fn next_page_cursor(&self) -> Option<&str> {
        self.next_page_cursor.as_deref()
    }
}

/// Normalized Bybit Spot instrument metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitSpotInstrument {
    symbol_id: u64,
    symbol: Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    symbol_type: Option<String>,
    legacy_innovation: Option<String>,
    xstock_multiplier: Option<Price>,
    provider_status: String,
    status: TradingStatus,
    margin_trading: Option<String>,
    special_treatment_tag: Option<String>,
    lot_size_filter: Option<BybitSpotLotSizeFilter>,
    price_filter: Option<BybitSpotPriceFilter>,
    risk_parameters: Option<BybitSpotRiskParameters>,
}

impl BybitSpotInstrument {
    fn parse(value: &Value) -> Result<Self, BybitSpotParseError> {
        let symbol_id = required_u64(value, "symbolId")?;
        let symbol_raw = required_string(value, "symbol")?;
        let base_raw = required_string(value, "baseCoin")?;
        let quote_raw = required_string(value, "quoteCoin")?;
        let provider_status = required_string(value, "status")?.to_owned();
        let xstock_multiplier = optional_decimal::<Price>(value, "xstockMultiplier")?;
        if let Some(multiplier) = xstock_multiplier
            && !multiplier.is_positive()
        {
            return Err(invalid("xstockMultiplier", multiplier));
        }
        Ok(Self {
            symbol_id,
            symbol: Symbol::new(symbol_raw).map_err(|_| invalid("symbol", symbol_raw))?,
            base_asset: AssetCode::new(base_raw).map_err(|_| invalid("baseCoin", base_raw))?,
            quote_asset: AssetCode::new(quote_raw).map_err(|_| invalid("quoteCoin", quote_raw))?,
            symbol_type: optional_string(value, "symbolType")?,
            legacy_innovation: optional_scalar_text(value, "innovation")?,
            xstock_multiplier,
            status: normalize_status(&provider_status),
            provider_status,
            margin_trading: optional_string(value, "marginTrading")?,
            special_treatment_tag: optional_scalar_text(value, "stTag")?,
            lot_size_filter: optional_object(value, "lotSizeFilter")?
                .map(BybitSpotLotSizeFilter::parse)
                .transpose()?,
            price_filter: optional_object(value, "priceFilter")?
                .map(BybitSpotPriceFilter::parse)
                .transpose()?,
            risk_parameters: optional_object(value, "riskParameters")?
                .map(BybitSpotRiskParameters::parse)
                .transpose()?,
        })
    }

    /// Returns the provider symbol ID, not a Candela canonical ID.
    pub const fn symbol_id(&self) -> u64 {
        self.symbol_id
    }
    /// Returns the exact exchange symbol.
    pub fn symbol(&self) -> &Symbol {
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
    /// Returns the provider region/type classification.
    pub fn symbol_type(&self) -> Option<&str> {
        self.symbol_type.as_deref()
    }
    /// Returns the deprecated innovation field, when supplied.
    pub fn legacy_innovation(&self) -> Option<&str> {
        self.legacy_innovation.as_deref()
    }
    /// Returns the XStocks multiplier without applying its conversion formula.
    pub const fn xstock_multiplier(&self) -> Option<Price> {
        self.xstock_multiplier
    }
    /// Returns the original provider lifecycle status.
    pub fn provider_status(&self) -> &str {
        &self.provider_status
    }
    /// Returns the conservative normalized lifecycle status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns raw account-mode-specific margin trading capability.
    pub fn margin_trading(&self) -> Option<&str> {
        self.margin_trading.as_deref()
    }
    /// Returns the raw special-treatment tag.
    pub fn special_treatment_tag(&self) -> Option<&str> {
        self.special_treatment_tag.as_deref()
    }
    /// Returns the Spot lot-size filter.
    pub fn lot_size_filter(&self) -> Option<&BybitSpotLotSizeFilter> {
        self.lot_size_filter.as_ref()
    }
    /// Returns the Spot price filter.
    pub fn price_filter(&self) -> Option<&BybitSpotPriceFilter> {
        self.price_filter.as_ref()
    }
    /// Returns provider price-limit risk parameters.
    pub fn risk_parameters(&self) -> Option<&BybitSpotRiskParameters> {
        self.risk_parameters.as_ref()
    }
}

/// Bybit Spot quantity and amount constraints.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BybitSpotLotSizeFilter {
    /// Base precision value, retained without interpreting it as decimal places.
    pub base_precision: Option<String>,
    /// Quote precision value, retained without interpreting it as decimal places.
    pub quote_precision: Option<String>,
    /// Deprecated minimum quantity.
    pub deprecated_minimum_order_quantity: Option<Volume>,
    /// Deprecated maximum quantity.
    pub deprecated_maximum_order_quantity: Option<Volume>,
    /// Minimum order amount; denomination is not asserted.
    pub minimum_order_amount: Option<Notional>,
    /// Deprecated maximum order amount.
    pub deprecated_maximum_order_amount: Option<Notional>,
    /// Maximum limit-order quantity.
    pub maximum_limit_order_quantity: Option<Volume>,
    /// Maximum market-order quantity.
    pub maximum_market_order_quantity: Option<Volume>,
    /// Maximum post-only/RPI limit-order size.
    pub post_only_maximum_limit_order_size: Option<Volume>,
}

impl BybitSpotLotSizeFilter {
    fn parse(value: &Value) -> Result<Self, BybitSpotParseError> {
        Ok(Self {
            base_precision: optional_decimal_text::<Price>(value, "basePrecision")?,
            quote_precision: optional_decimal_text::<Price>(value, "quotePrecision")?,
            deprecated_minimum_order_quantity: optional_decimal(value, "minOrderQty")?,
            deprecated_maximum_order_quantity: optional_decimal(value, "maxOrderQty")?,
            minimum_order_amount: optional_decimal(value, "minOrderAmt")?,
            deprecated_maximum_order_amount: optional_decimal(value, "maxOrderAmt")?,
            maximum_limit_order_quantity: optional_decimal(value, "maxLimitOrderQty")?,
            maximum_market_order_quantity: optional_decimal(value, "maxMarketOrderQty")?,
            post_only_maximum_limit_order_size: optional_decimal(
                value,
                "postOnlyMaxLimitOrderSize",
            )?,
        })
    }
}

/// Bybit Spot price filter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BybitSpotPriceFilter {
    /// Positive price tick size.
    pub tick_size: PriceIncrement,
}

impl BybitSpotPriceFilter {
    fn parse(value: &Value) -> Result<Self, BybitSpotParseError> {
        let raw = decimal_field::<Price>(value, "tickSize")?;
        Ok(Self {
            tick_size: PriceIncrement::new(raw).map_err(|_| invalid("tickSize", raw))?,
        })
    }
}

/// Bybit Spot price-limit ratios, retained independently and exactly.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitSpotRiskParameters {
    /// Provider ratio X.
    pub price_limit_ratio_x: Option<String>,
    /// Provider ratio Y.
    pub price_limit_ratio_y: Option<String>,
}

impl BybitSpotRiskParameters {
    fn parse(value: &Value) -> Result<Self, BybitSpotParseError> {
        Ok(Self {
            price_limit_ratio_x: optional_decimal_text::<Price>(value, "priceLimitRatioX")?,
            price_limit_ratio_y: optional_decimal_text::<Price>(value, "priceLimitRatioY")?,
        })
    }
}

/// Errors returned while parsing Bybit V5 Spot metadata.
#[derive(Debug, Error)]
pub enum BybitSpotParseError {
    /// The JSON response is malformed.
    #[error("invalid Bybit Spot JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid Bybit Spot field {0}")]
    MissingField(&'static str),
    /// Bybit returned a non-success API response.
    #[error("Bybit API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// Two records contain the same exchange symbol.
    #[error("duplicate Bybit Spot symbol {0}")]
    DuplicateSymbol(String),
    /// Two records contain the same provider symbol ID.
    #[error("duplicate Bybit Spot symbol ID {0}")]
    DuplicateSymbolId(u64),
    /// A provider value is invalid.
    #[error("invalid Bybit Spot field {field} value {value}")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original rejected value.
        value: String,
    },
}

fn normalize_status(raw: &str) -> TradingStatus {
    match raw {
        "Trading" => TradingStatus::Trading,
        "PreLaunch" => TradingStatus::PreLaunch,
        "Settling" | "Delivering" => TradingStatus::Suspended,
        "Closed" => TradingStatus::Delisted,
        _ => TradingStatus::Unknown,
    }
}
