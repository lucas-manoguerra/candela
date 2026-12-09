//! Explicit mapping from normalized OKX Spot metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, ExchangeAssetReference, InstrumentListing, InstrumentTradingRules,
        ListingStatusSnapshot, MarketCatalog, OrderQuantityUnit, RulesRevision, TradingRulesError,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::MarketTimestamp,
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::spot::OkxSpotInstrument;

/// Errors mapping an OKX Spot instrument into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum OkxSpotDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("OKX asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by OKX is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical Spot pair has not been registered.
    #[error("canonical OKX Spot pair {base}/{quote} is not registered")]
    CanonicalSpotNotRegistered {
        /// Canonical base asset identity.
        base: AssetId,
        /// Canonical quote asset identity.
        quote: AssetId,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid OKX exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid OKX Spot trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized OKX Spot instrument into a canonical discovery record.
///
/// The catalog must already contain explicit OKX asset-reference bindings and the
/// canonical ordered Spot pair. The exact provider instrument ID is retained.
/// Quantity rules use base-asset units. Provider maximum sizes and amount caps are
/// intentionally retained in the normalized model because generic rules do not
/// represent order-type-specific maximum constraints.
pub fn to_discovered_instrument(
    spot: &OkxSpotInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, OkxSpotDiscoveryError> {
    let base_asset = resolve_asset(catalog, spot.base_asset())?;
    let quote_asset = resolve_asset(catalog, spot.quote_asset())?;
    let instrument_id = catalog
        .spot_instrument_id(base_asset.id(), quote_asset.id())
        .ok_or_else(|| OkxSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        })?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        OkxSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        }
    })?;

    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Okx,
        spot.instrument_id().clone(),
        MarketProduct::Spot,
    );
    let trading_rules = InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        spot.price_tick(),
        spot.quantity_step(),
        OrderQuantityUnit::BaseAsset,
        Some(spot.minimum_quantity()),
        None,
        spot.status(),
    )?;

    let assets = if base_asset.id() == quote_asset.id() {
        vec![base_asset]
    } else {
        vec![base_asset, quote_asset]
    };

    let listing_status = ListingStatusSnapshot::new(listing.clone(), observed_at, spot.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, Some(trading_rules))
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    code: &AssetCode,
) -> Result<Asset, OkxSpotDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Okx, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| OkxSpotDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| OkxSpotDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
