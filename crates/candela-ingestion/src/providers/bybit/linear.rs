//! Bybit V5 Linear contract metadata normalization.
//!
//! This parser handles one response page. The caller owns cursor-based pagination and transport.

#[path = "linear_accessors.rs"]
mod accessors;
#[path = "linear_filters.rs"]
mod filters;
#[path = "linear_parse.rs"]
mod parse;
#[path = "linear_prelisting.rs"]
mod prelisting;
pub use filters::{
    BybitLinearLeverageFilter, BybitLinearLotSizeFilter, BybitLinearPriceFilter,
    BybitLinearRiskParameters,
};
use prelisting::parse_prelisting;
pub use prelisting::{BybitAuctionFeeInfo, BybitPreListingInfo, BybitPreListingPhase};

use std::collections::BTreeSet;

use candela_domain::{
    instrument::{Symbol, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Price},
};
use parse::{
    optional_bool, optional_decimal, optional_object, optional_string, optional_u32, optional_u64,
    required_string, scalar_text,
};
use serde_json::Value;
use thiserror::Error;

/// Parsed Bybit V5 Linear instruments response page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitLinearInstruments {
    instruments: Vec<BybitLinearInstrument>,
    next_page_cursor: String,
}

impl BybitLinearInstruments {
    /// Parses one V5 instruments-info response page for category linear.
    pub fn parse(json: &str) -> Result<Self, BybitLinearParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code =
            scalar_text(&root, "retCode")?.ok_or(BybitLinearParseError::MissingField("retCode"))?;
        if code != "0" {
            return Err(BybitLinearParseError::ApiError {
                code,
                message: optional_string(&root, "retMsg")?.unwrap_or_default(),
            });
        }
        let result = parse::object_field(&root, "result")?;
        let category = required_string(result, "category")?;
        if category != "linear" {
            return Err(invalid("result.category", category));
        }
        let cursor = optional_string(result, "nextPageCursor")?
            .ok_or(BybitLinearParseError::MissingField("result.nextPageCursor"))?;
        let values = result
            .get("list")
            .and_then(Value::as_array)
            .ok_or(BybitLinearParseError::MissingField("result.list"))?;

        let mut symbols = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let instrument = BybitLinearInstrument::parse(value)?;
            if !symbols.insert(instrument.symbol.clone()) {
                return Err(BybitLinearParseError::DuplicateSymbol(
                    instrument.symbol.to_string(),
                ));
            }
            if let Some(id) = instrument.symbol_id
                && !ids.insert(id)
            {
                return Err(BybitLinearParseError::DuplicateSymbolId(id));
            }
            instruments.push(instrument);
        }
        Ok(Self {
            instruments,
            next_page_cursor: cursor,
        })
    }

    /// Returns instruments in provider response order for this page.
    pub fn instruments(&self) -> &[BybitLinearInstrument] {
        &self.instruments
    }
    /// Returns the opaque cursor to pass to the next request; empty means no next page.
    pub fn next_page_cursor(&self) -> &str {
        &self.next_page_cursor
    }
}

/// Known Bybit Linear contract lifecycle shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BybitLinearContractKind {
    /// Linear perpetual contract without a scheduled expiry.
    Perpetual,
    /// Linear dated future with an exact delivery/expiry instant.
    DatedFuture,
    /// Provider contract type is unknown or does not contain enough lifecycle information.
    Unknown,
}

/// Normalized Bybit V5 Linear contract metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitLinearInstrument {
    symbol_id: Option<u64>,
    symbol: Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    settlement_asset: Option<AssetCode>,
    provider_contract_type: String,
    contract_kind: BybitLinearContractKind,
    provider_status: String,
    status: TradingStatus,
    symbol_type: Option<String>,
    provider_launch_time: Option<String>,
    launch_time: Option<MarketTimestamp>,
    provider_delivery_time: Option<String>,
    delivery_time: Option<MarketTimestamp>,
    expiry: Option<MarketTimestamp>,
    perpetual_delisting_time: Option<MarketTimestamp>,
    delivery_fee_rate: Option<Price>,
    price_scale: Option<String>,
    leverage_filter: Option<BybitLinearLeverageFilter>,
    price_filter: Option<BybitLinearPriceFilter>,
    lot_size_filter: Option<BybitLinearLotSizeFilter>,
    unified_margin_trade: Option<bool>,
    funding_interval_minutes: Option<u32>,
    copy_trading: Option<String>,
    upper_funding_rate: Option<Price>,
    lower_funding_rate: Option<Price>,
    display_name: Option<String>,
    full_name: Option<String>,
    market_region: Option<String>,
    underlying_ticker: Option<String>,
    tags: Vec<String>,
    forbid_unrealized_profit_withdrawal: Option<bool>,
    risk_parameters: Option<BybitLinearRiskParameters>,
    is_pre_listing: Option<bool>,
    pre_listing_info: Option<BybitPreListingInfo>,
}

impl BybitLinearInstrument {
    fn parse(value: &Value) -> Result<Self, BybitLinearParseError> {
        let symbol_raw = required_string(value, "symbol")?;
        let provider_contract_type = required_string(value, "contractType")?.to_owned();
        let provider_status = required_string(value, "status")?.to_owned();
        let provider_launch_time = optional_string(value, "launchTime")?;
        let launch_time = provider_launch_time
            .as_deref()
            .map(|raw| parse::timestamp_text("launchTime", raw))
            .transpose()?;
        let provider_delivery_time = optional_string(value, "deliveryTime")?;
        let delivery_time = provider_delivery_time
            .as_deref()
            .map(|raw| parse::optional_timestamp_text("deliveryTime", raw))
            .transpose()?
            .flatten();

        let (contract_kind, expiry, perpetual_delisting_time) =
            match provider_contract_type.as_str() {
                "LinearPerpetual" => (BybitLinearContractKind::Perpetual, None, delivery_time),
                "LinearFutures" => {
                    let expiry = delivery_time
                        .ok_or_else(|| invalid("deliveryTime", "missing dated-futures expiry"))?;
                    (BybitLinearContractKind::DatedFuture, Some(expiry), None)
                }
                _ => (BybitLinearContractKind::Unknown, None, None),
            };

        let tags = parse::string_array(value, "tags")?;
        let is_pre_listing = optional_bool(value, "isPreListing")?;
        let pre_listing_info = optional_object(value, "preListingInfo")?
            .map(parse_prelisting)
            .transpose()?;
        if is_pre_listing == Some(true) && pre_listing_info.is_none() {
            return Err(BybitLinearParseError::MissingField("preListingInfo"));
        }

        Ok(Self {
            symbol_id: optional_u64(value, "symbolId")?,
            symbol: Symbol::new(symbol_raw).map_err(|_| invalid("symbol", symbol_raw))?,
            base_asset: AssetCode::new(required_string(value, "baseCoin")?).map_err(|_| {
                invalid(
                    "baseCoin",
                    required_string(value, "baseCoin").unwrap_or_default(),
                )
            })?,
            quote_asset: AssetCode::new(required_string(value, "quoteCoin")?).map_err(|_| {
                invalid(
                    "quoteCoin",
                    required_string(value, "quoteCoin").unwrap_or_default(),
                )
            })?,
            settlement_asset: optional_string(value, "settleCoin")?
                .map(|raw| AssetCode::new(raw.clone()).map_err(|_| invalid("settleCoin", raw)))
                .transpose()?,
            provider_contract_type,
            contract_kind,
            status: normalize_status(&provider_status),
            provider_status,
            symbol_type: optional_string(value, "symbolType")?,
            provider_launch_time,
            launch_time,
            provider_delivery_time,
            delivery_time,
            expiry,
            perpetual_delisting_time,
            delivery_fee_rate: optional_decimal(value, "deliveryFeeRate")?,
            price_scale: optional_string(value, "priceScale")?,
            leverage_filter: optional_object(value, "leverageFilter")?
                .map(BybitLinearLeverageFilter::parse)
                .transpose()?,
            price_filter: optional_object(value, "priceFilter")?
                .map(BybitLinearPriceFilter::parse)
                .transpose()?,
            lot_size_filter: optional_object(value, "lotSizeFilter")?
                .map(BybitLinearLotSizeFilter::parse)
                .transpose()?,
            unified_margin_trade: optional_bool(value, "unifiedMarginTrade")?,
            funding_interval_minutes: optional_u32(value, "fundingInterval")?,
            copy_trading: optional_string(value, "copyTrading")?,
            upper_funding_rate: optional_decimal(value, "upperFundingRate")?,
            lower_funding_rate: optional_decimal(value, "lowerFundingRate")?,
            display_name: optional_string(value, "displayName")?,
            full_name: optional_string(value, "fullName")?,
            market_region: optional_string(value, "marketRegion")?,
            underlying_ticker: optional_string(value, "underlyingTicker")?,
            tags,
            forbid_unrealized_profit_withdrawal: optional_bool(value, "forbidUplWithdrawal")?,
            risk_parameters: optional_object(value, "riskParameters")?
                .map(BybitLinearRiskParameters::parse)
                .transpose()?,
            is_pre_listing,
            pre_listing_info,
        })
    }
}
/// Errors returned while parsing Bybit V5 Linear metadata.
#[derive(Debug, Error)]
pub enum BybitLinearParseError {
    /// The JSON response is malformed.
    #[error("invalid Bybit Linear JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid Bybit Linear field {0}")]
    MissingField(&'static str),
    /// Bybit returned a non-success API response.
    #[error("Bybit API error {code}: {message}")]
    ApiError {
        /// Provider response code.
        code: String,
        /// Provider response message.
        message: String,
    },
    /// Two records contain the same symbol.
    #[error("duplicate Bybit Linear symbol {0}")]
    DuplicateSymbol(String),
    /// Two records contain the same provider symbol ID.
    #[error("duplicate Bybit Linear symbol ID {0}")]
    DuplicateSymbolId(u64),
    /// A provider value is invalid.
    #[error("invalid Bybit Linear field {field} value {value}")]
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
        "PreLaunch" | "PendingOpen" => TradingStatus::PreLaunch,
        "Settling" | "Delivering" => TradingStatus::Suspended,
        "Closed" => TradingStatus::Delisted,
        _ => TradingStatus::Unknown,
    }
}

fn invalid(field: &'static str, value: impl ToString) -> BybitLinearParseError {
    BybitLinearParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}
