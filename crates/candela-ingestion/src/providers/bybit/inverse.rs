//! Bybit V5 Inverse contract metadata normalization.
//!
//! This parser handles one response page. The caller owns cursor-based pagination and transport.

#[path = "inverse_accessors.rs"]
mod accessors;

/// Shared parser error retained under the category-specific public name.
pub type BybitInverseParseError = super::contract_common::BybitContractParseError;
/// Category-specific name for the shared Bybit leverage filter.
pub type BybitInverseLeverageFilter = super::contract_common::BybitContractLeverageFilter;
/// Category-specific name for the shared Bybit price filter.
pub type BybitInversePriceFilter = super::contract_common::BybitContractPriceFilter;
/// Category-specific name for the shared Bybit lot-size filter.
pub type BybitInverseLotSizeFilter = super::contract_common::BybitContractLotSizeFilter;
/// Category-specific name for the shared Bybit risk parameters.
pub type BybitInverseRiskParameters = super::contract_common::BybitContractRiskParameters;
use super::contract_common::prelisting::parse_prelisting;
pub use super::contract_common::{BybitAuctionFeeInfo, BybitPreListingInfo, BybitPreListingPhase};
use super::contract_common::{invalid, normalize_status, parse};
use parse::{
    optional_bool, optional_decimal, optional_object, optional_string, optional_u32, optional_u64,
    required_string, scalar_text,
};

use std::{collections::BTreeSet, str::FromStr};

use candela_domain::{
    instrument::{ContractSize, OrderQuantityUnit, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Price, Volume},
};
use serde_json::Value;
/// Parsed Bybit V5 Inverse instruments response page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitInverseInstruments {
    instruments: Vec<BybitInverseInstrument>,
    next_page_cursor: String,
}

impl BybitInverseInstruments {
    /// Parses one V5 instruments-info response page for category inverse.
    pub fn parse(json: &str) -> Result<Self, BybitInverseParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = scalar_text(&root, "retCode")?
            .ok_or(BybitInverseParseError::MissingField("retCode"))?;
        if code != "0" {
            return Err(BybitInverseParseError::ApiError {
                code,
                message: optional_string(&root, "retMsg")?.unwrap_or_default(),
            });
        }
        let result = parse::object_field(&root, "result")?;
        let category = required_string(result, "category")?;
        if category != "inverse" {
            return Err(invalid("result.category", category));
        }
        let cursor = optional_string(result, "nextPageCursor")?.ok_or(
            BybitInverseParseError::MissingField("result.nextPageCursor"),
        )?;
        let values = result
            .get("list")
            .and_then(Value::as_array)
            .ok_or(BybitInverseParseError::MissingField("result.list"))?;

        let mut symbols = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let instrument = BybitInverseInstrument::parse(value)?;
            if !symbols.insert(instrument.symbol.clone()) {
                return Err(BybitInverseParseError::DuplicateSymbol(
                    instrument.symbol.to_string(),
                ));
            }
            if let Some(id) = instrument.symbol_id
                && !ids.insert(id)
            {
                return Err(BybitInverseParseError::DuplicateSymbolId(id));
            }
            instruments.push(instrument);
        }
        Ok(Self {
            instruments,
            next_page_cursor: cursor,
        })
    }

    /// Returns instruments in provider response order for this page.
    pub fn instruments(&self) -> &[BybitInverseInstrument] {
        &self.instruments
    }
    /// Returns the opaque cursor to pass to the next request; empty means no next page.
    pub fn next_page_cursor(&self) -> &str {
        &self.next_page_cursor
    }
}

/// Known Bybit Inverse contract lifecycle shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BybitInverseContractKind {
    /// Inverse perpetual contract without a scheduled expiry.
    Perpetual,
    /// Inverse dated future with an exact delivery/expiry instant.
    DatedFuture,
    /// Provider contract type is unknown or does not contain enough lifecycle information.
    Unknown,
}

/// Normalized Bybit V5 Inverse contract metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitInverseInstrument {
    symbol_id: Option<u64>,
    symbol: Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    settlement_asset: Option<AssetCode>,
    order_quantity_unit: OrderQuantityUnit,
    provider_contract_type: String,
    contract_kind: BybitInverseContractKind,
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
    leverage_filter: Option<BybitInverseLeverageFilter>,
    price_filter: Option<BybitInversePriceFilter>,
    lot_size_filter: Option<BybitInverseLotSizeFilter>,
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
    risk_parameters: Option<BybitInverseRiskParameters>,
    is_pre_listing: Option<bool>,
    pre_listing_info: Option<BybitPreListingInfo>,
}

impl BybitInverseInstrument {
    fn parse(value: &Value) -> Result<Self, BybitInverseParseError> {
        let symbol_raw = required_string(value, "symbol")?;
        let base_raw = required_string(value, "baseCoin")?;
        let quote_raw = required_string(value, "quoteCoin")?;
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
                "InversePerpetual" => (BybitInverseContractKind::Perpetual, None, delivery_time),
                "InverseFutures" => {
                    let expiry = delivery_time
                        .ok_or_else(|| invalid("deliveryTime", "missing dated-futures expiry"))?;
                    (BybitInverseContractKind::DatedFuture, Some(expiry), None)
                }
                _ => (BybitInverseContractKind::Unknown, None, None),
            };

        let tags = parse::string_array(value, "tags")?;
        let is_pre_listing = optional_bool(value, "isPreListing")?;
        let pre_listing_info = optional_object(value, "preListingInfo")?
            .map(parse_prelisting)
            .transpose()?;
        if is_pre_listing == Some(true) && pre_listing_info.is_none() {
            return Err(BybitInverseParseError::MissingField("preListingInfo"));
        }
        let order_quantity_unit = inverse_quantity_unit()?;

        Ok(Self {
            symbol_id: optional_u64(value, "symbolId")?,
            symbol: Symbol::new(symbol_raw).map_err(|_| invalid("symbol", symbol_raw))?,
            base_asset: AssetCode::new(base_raw).map_err(|_| invalid("baseCoin", base_raw))?,
            quote_asset: AssetCode::new(quote_raw).map_err(|_| invalid("quoteCoin", quote_raw))?,
            settlement_asset: optional_string(value, "settleCoin")?
                .map(|raw| AssetCode::new(raw.clone()).map_err(|_| invalid("settleCoin", raw)))
                .transpose()?,
            order_quantity_unit,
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
                .map(BybitInverseLeverageFilter::parse)
                .transpose()?,
            price_filter: optional_object(value, "priceFilter")?
                .map(BybitInversePriceFilter::parse)
                .transpose()?,
            lot_size_filter: optional_object(value, "lotSizeFilter")?
                .map(BybitInverseLotSizeFilter::parse)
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
                .map(BybitInverseRiskParameters::parse)
                .transpose()?,
            is_pre_listing,
            pre_listing_info,
        })
    }
}

fn inverse_quantity_unit() -> Result<OrderQuantityUnit, BybitInverseParseError> {
    let amount = Volume::from_str("1").map_err(|_| invalid("inverseContractSize", "1"))?;
    let denomination =
        AssetCode::new("USD").map_err(|_| invalid("inverseContractDenomination", "USD"))?;
    let contract_size =
        ContractSize::new(amount, denomination).map_err(|_| invalid("inverseContractSize", "1"))?;
    Ok(OrderQuantityUnit::Contracts(contract_size))
}
