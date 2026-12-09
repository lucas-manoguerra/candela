//! Shared, category-independent Bybit V5 contract metadata primitives.

#[path = "contract_filters.rs"]
pub(crate) mod filters;
#[path = "contract_parse.rs"]
pub(crate) mod parse;
#[path = "contract_prelisting.rs"]
pub(crate) mod prelisting;

use thiserror::Error;

/// Errors shared by Bybit V5 Linear and Inverse metadata normalizers.
#[derive(Debug, Error)]
pub enum BybitContractParseError {
    /// The JSON response is malformed.
    #[error("invalid Bybit contract JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A required field is missing or has an unsupported JSON type.
    #[error("missing or invalid Bybit contract field {0}")]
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
    #[error("duplicate Bybit contract symbol {0}")]
    DuplicateSymbol(String),
    /// Two records contain the same provider symbol ID.
    #[error("duplicate Bybit contract symbol ID {0}")]
    DuplicateSymbolId(u64),
    /// A provider value is invalid.
    #[error("invalid Bybit contract field {field} value {value}")]
    InvalidValue {
        /// Provider field that failed validation.
        field: &'static str,
        /// Original rejected value.
        value: String,
    },
}

pub(crate) fn invalid(field: &'static str, value: impl ToString) -> BybitContractParseError {
    BybitContractParseError::InvalidValue {
        field,
        value: value.to_string(),
    }
}

pub(crate) fn normalize_status(raw: &str) -> candela_domain::instrument::TradingStatus {
    use candela_domain::instrument::TradingStatus;

    match raw {
        "Trading" => TradingStatus::Trading,
        "PreLaunch" | "PendingOpen" => TradingStatus::PreLaunch,
        "Settling" | "Delivering" => TradingStatus::Suspended,
        "Closed" => TradingStatus::Delisted,
        _ => TradingStatus::Unknown,
    }
}

pub use filters::{
    BybitContractLeverageFilter, BybitContractLotSizeFilter, BybitContractPriceFilter,
    BybitContractRiskParameters,
};
pub use prelisting::{BybitAuctionFeeInfo, BybitPreListingInfo, BybitPreListingPhase};
