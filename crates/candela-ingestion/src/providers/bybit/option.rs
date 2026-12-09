//! Bybit V5 Options instrument metadata normalization.
//!
//! This parser handles one response page. The caller owns cursor-based pagination and transport.

#[path = "option_accessors.rs"]
mod accessors;

/// Shared Bybit V5 metadata parse error under the Options-specific API name.
pub type BybitOptionParseError = super::contract_common::BybitContractParseError;
/// Shared exact price filter under the Options-specific API name.
pub type BybitOptionPriceFilter = super::contract_common::BybitContractPriceFilter;
/// Shared exact quantity filter under the Options-specific API name.
pub type BybitOptionLotSizeFilter = super::contract_common::BybitContractLotSizeFilter;

use super::contract_common::{invalid, normalize_status, parse};
use parse::{
    optional_decimal, optional_object, optional_string, optional_u64, required_string, scalar_text,
};

use std::collections::BTreeSet;

use candela_domain::{
    instrument::{OrderQuantityUnit, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Price},
};
use serde_json::Value;

/// Parsed Bybit V5 Options instruments response page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitOptionInstruments {
    instruments: Vec<BybitOptionInstrument>,
    next_page_cursor: String,
}

impl BybitOptionInstruments {
    /// Parses one V5 instruments-info response page for category option.
    pub fn parse(json: &str) -> Result<Self, BybitOptionParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code =
            scalar_text(&root, "retCode")?.ok_or(BybitOptionParseError::MissingField("retCode"))?;
        if code != "0" {
            return Err(BybitOptionParseError::ApiError {
                code,
                message: optional_string(&root, "retMsg")?.unwrap_or_default(),
            });
        }
        let result = parse::object_field(&root, "result")?;
        let category = required_string(result, "category")?;
        if category != "option" {
            return Err(invalid("result.category", category));
        }
        let cursor = optional_string(result, "nextPageCursor")?
            .ok_or(BybitOptionParseError::MissingField("result.nextPageCursor"))?;
        let values = result
            .get("list")
            .and_then(Value::as_array)
            .ok_or(BybitOptionParseError::MissingField("result.list"))?;

        let mut symbols = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut instruments = Vec::with_capacity(values.len());
        for value in values {
            let instrument = BybitOptionInstrument::parse(value)?;
            if !symbols.insert(instrument.symbol.clone()) {
                return Err(BybitOptionParseError::DuplicateSymbol(
                    instrument.symbol.to_string(),
                ));
            }
            if let Some(id) = instrument.symbol_id
                && !ids.insert(id)
            {
                return Err(BybitOptionParseError::DuplicateSymbolId(id));
            }
            instruments.push(instrument);
        }
        Ok(Self {
            instruments,
            next_page_cursor: cursor,
        })
    }

    /// Returns instruments in provider response order for this page.
    pub fn instruments(&self) -> &[BybitOptionInstrument] {
        &self.instruments
    }

    /// Returns the opaque cursor to pass to the next request; empty means no next page.
    pub fn next_page_cursor(&self) -> &str {
        &self.next_page_cursor
    }
}

/// Normalized Bybit Options call/put classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BybitOptionType {
    /// Call option.
    Call,
    /// Put option.
    Put,
    /// Unknown provider value.
    Unknown,
}

/// Normalized Bybit V5 Options instrument metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitOptionInstrument {
    symbol_id: Option<u64>,
    symbol: Symbol,
    base_asset: AssetCode,
    quote_asset: AssetCode,
    settlement_asset: Option<AssetCode>,
    provider_options_type: String,
    option_type: BybitOptionType,
    strike_price: Option<Price>,
    provider_launch_time: Option<String>,
    launch_time: Option<MarketTimestamp>,
    provider_delivery_time: String,
    expiry: MarketTimestamp,
    provider_status: String,
    status: TradingStatus,
    delivery_fee_rate: Option<Price>,
    price_filter: Option<BybitOptionPriceFilter>,
    lot_size_filter: Option<BybitOptionLotSizeFilter>,
    display_name: Option<String>,
    order_quantity_unit: OrderQuantityUnit,
}

impl BybitOptionInstrument {
    fn parse(value: &Value) -> Result<Self, BybitOptionParseError> {
        let symbol_raw = required_string(value, "symbol")?;
        let base_raw = required_string(value, "baseCoin")?;
        let quote_raw = required_string(value, "quoteCoin")?;
        let provider_options_type = required_string(value, "optionsType")?.to_owned();
        let option_type = match provider_options_type.as_str() {
            "Call" => BybitOptionType::Call,
            "Put" => BybitOptionType::Put,
            _ => BybitOptionType::Unknown,
        };
        let strike_price = parse_strike_price(symbol_raw, option_type)?;
        let provider_delivery_time = required_string(value, "deliveryTime")?.to_owned();
        let expiry = parse::timestamp_text("deliveryTime", &provider_delivery_time)?;
        let provider_launch_time = optional_string(value, "launchTime")?;
        let launch_time = provider_launch_time
            .as_deref()
            .map(|raw| parse::timestamp_text("launchTime", raw))
            .transpose()?;
        let provider_status = required_string(value, "status")?.to_owned();

        Ok(Self {
            symbol_id: optional_u64(value, "symbolId")?,
            symbol: Symbol::new(symbol_raw).map_err(|_| invalid("symbol", symbol_raw))?,
            base_asset: AssetCode::new(base_raw).map_err(|_| invalid("baseCoin", base_raw))?,
            quote_asset: AssetCode::new(quote_raw).map_err(|_| invalid("quoteCoin", quote_raw))?,
            settlement_asset: optional_string(value, "settleCoin")?
                .map(|raw| AssetCode::new(raw.clone()).map_err(|_| invalid("settleCoin", raw)))
                .transpose()?,
            provider_options_type,
            option_type,
            strike_price,
            provider_launch_time,
            launch_time,
            provider_delivery_time,
            expiry,
            status: normalize_status(&provider_status),
            provider_status,
            delivery_fee_rate: optional_decimal(value, "deliveryFeeRate")?,
            price_filter: optional_object(value, "priceFilter")?
                .map(BybitOptionPriceFilter::parse)
                .transpose()?,
            lot_size_filter: optional_object(value, "lotSizeFilter")?
                .map(BybitOptionLotSizeFilter::parse)
                .transpose()?,
            display_name: optional_string(value, "displayName")?,
            order_quantity_unit: OrderQuantityUnit::BaseAsset,
        })
    }
}

fn parse_strike_price(
    symbol: &str,
    option_type: BybitOptionType,
) -> Result<Option<Price>, BybitOptionParseError> {
    let segments = symbol.split('-').collect::<Vec<_>>();
    if segments.len() < 4 {
        return Ok(None);
    }
    let option_code = segments[3];
    if !matches!(option_code, "C" | "P") {
        return Ok(None);
    }
    let expected_code = match option_type {
        BybitOptionType::Call => Some("C"),
        BybitOptionType::Put => Some("P"),
        BybitOptionType::Unknown => None,
    };
    if expected_code.is_some_and(|expected| expected != option_code) {
        return Err(invalid("symbol", symbol));
    }
    let strike = segments[2]
        .parse::<Price>()
        .map_err(|_| invalid("symbol.strike", segments[2]))?;
    if !strike.is_positive() {
        return Err(invalid("symbol.strike", segments[2]));
    }
    Ok(Some(strike))
}
