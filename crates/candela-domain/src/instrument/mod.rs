//! Instrument identity and market-facing listing metadata.

mod asset;
mod asset_reference;
mod canonical;
mod canonical_derivative;
mod entity;
mod identifier;
mod listing;
mod listing_catalog;
mod listing_status;
mod listing_status_catalog;
mod market_catalog;
mod quantity_unit;
mod symbol;
mod trading_rules;
mod trading_rules_catalog;

pub use asset::{Asset, AssetError, AssetId};
pub use asset_reference::ExchangeAssetReference;
pub use canonical::{CanonicalInstrument, InstrumentKind};
pub use canonical_derivative::{
    CanonicalContractSize, CanonicalContractSizeError, CanonicalDerivativeTerms,
};
pub use entity::Instrument;
pub use identifier::{IdentifierError, InstrumentId, VenueId};
pub use listing::InstrumentListing;
pub use listing_catalog::{ListingCatalog, ListingCatalogError};
pub use listing_status::ListingStatusSnapshot;
pub use listing_status_catalog::ListingStatusCatalogError;
pub use market_catalog::{MarketCatalog, MarketCatalogError};
pub use quantity_unit::{ContractSize, ContractSizeError, OrderQuantityUnit};
pub use symbol::Symbol;
pub use trading_rules::{
    InstrumentTradingRules, MinimumNotional, MinimumQuantity, PriceIncrement, QuantityIncrement,
    RulesRevision, TradingRulesError, TradingStatus,
};
pub use trading_rules_catalog::TradingRulesCatalogError;

#[cfg(test)]
mod listing_status_tests;

#[cfg(test)]
mod trading_rules_tests;

#[cfg(test)]
mod market_catalog_tests;

#[cfg(test)]
mod canonical_derivative_tests;

#[cfg(test)]
mod canonical_option_tests;
