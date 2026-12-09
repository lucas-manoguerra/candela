//! Bybit contract pre-market auction metadata shared by Linear and Inverse.

use candela_domain::market_data::{MarketTimestamp, Price};
use serde_json::Value;

use super::{BybitContractParseError, parse};

/// Pre-market auction metadata associated with a derivative instrument.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitPreListingInfo {
    /// Current auction phase reported by Bybit.
    pub current_auction_phase: Option<String>,
    /// Auction phases in provider response order.
    pub phases: Vec<BybitPreListingPhase>,
    /// Auction and continuous-trading fee rates.
    pub auction_fee_info: Option<BybitAuctionFeeInfo>,
    /// Whether the instrument skips the call-auction phase.
    pub skip_call_auction: Option<bool>,
}

/// One phase in the pre-market auction lifecycle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitPreListingPhase {
    /// Provider phase name.
    pub phase: String,
    /// Original start-time text.
    pub start_time_raw: String,
    /// Parsed UTC start instant.
    pub start_time: MarketTimestamp,
    /// Original end-time text; empty text represents an open-ended phase.
    pub end_time_raw: String,
    /// Parsed UTC end instant, if one is supplied.
    pub end_time: Option<MarketTimestamp>,
}

/// Fee rates associated with pre-market auction and continuous trading.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BybitAuctionFeeInfo {
    /// Auction-phase fee rate.
    pub auction_fee_rate: Option<Price>,
    /// Continuous-trading taker fee rate.
    pub taker_fee_rate: Option<Price>,
    /// Continuous-trading maker fee rate.
    pub maker_fee_rate: Option<Price>,
}

pub(crate) fn parse_prelisting(
    value: &Value,
) -> Result<BybitPreListingInfo, BybitContractParseError> {
    let phases = match value.get("phases") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().map(parse_phase).collect::<Result<_, _>>()?,
        _ => {
            return Err(BybitContractParseError::MissingField(
                "preListingInfo.phases",
            ));
        }
    };
    let auction_fee_info = parse::optional_object(value, "auctionFeeInfo")?
        .map(parse_fee_info)
        .transpose()?;
    Ok(BybitPreListingInfo {
        current_auction_phase: parse::optional_string(value, "curAuctionPhase")?,
        phases,
        auction_fee_info,
        skip_call_auction: parse::optional_bool(value, "skipCallAuction")?,
    })
}

fn parse_phase(value: &Value) -> Result<BybitPreListingPhase, BybitContractParseError> {
    let phase = parse::required_string(value, "phase")?.to_owned();
    let start_time_raw = parse::required_string(value, "startTime")?.to_owned();
    let start_time = parse::timestamp_text("preListingInfo.phases.startTime", &start_time_raw)?;
    let end_time_raw = parse::optional_string(value, "endTime")?.unwrap_or_default();
    let end_time = parse::optional_timestamp_text("preListingInfo.phases.endTime", &end_time_raw)?;
    Ok(BybitPreListingPhase {
        phase,
        start_time_raw,
        start_time,
        end_time_raw,
        end_time,
    })
}

fn parse_fee_info(value: &Value) -> Result<BybitAuctionFeeInfo, BybitContractParseError> {
    Ok(BybitAuctionFeeInfo {
        auction_fee_rate: parse::optional_decimal(value, "auctionFeeRate")?,
        taker_fee_rate: parse::optional_decimal(value, "takerFeeRate")?,
        maker_fee_rate: parse::optional_decimal(value, "makerFeeRate")?,
    })
}
