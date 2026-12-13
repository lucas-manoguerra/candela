//! Explicit mapping from normalized Bybit Spot metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, ExchangeAssetReference, InstrumentListing, ListingStatusSnapshot,
        MarketCatalog,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::MarketTimestamp,
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::spot::BybitSpotInstrument;

/// Errors mapping a Bybit Spot instrument into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BybitSpotDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Bybit asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Bybit is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical Spot pair has not been registered.
    #[error("canonical Bybit Spot pair {base}/{quote} is not registered")]
    CanonicalSpotNotRegistered {
        /// Canonical base asset identity.
        base: AssetId,
        /// Canonical quote asset identity.
        quote: AssetId,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Bybit exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
}

/// Converts one normalized Bybit Spot instrument into a canonical discovery record.
///
/// The catalog must already contain explicit Bybit asset-reference bindings and
/// the canonical Spot identity. This function never creates IDs or falls back to
/// ticker matching. Bybit Spot metadata does not expose a documented generic
/// quantity increment, so this adapter intentionally emits no generic rules snapshot.
/// The caller supplies the observation timestamp for the independent listing-status snapshot.
pub fn to_discovered_instrument(
    spot: &BybitSpotInstrument,
    catalog: &MarketCatalog,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BybitSpotDiscoveryError> {
    let base_asset = resolve_asset(catalog, spot.base_asset())?;
    let quote_asset = resolve_asset(catalog, spot.quote_asset())?;
    let instrument_id = catalog
        .spot_instrument_id(base_asset.id(), quote_asset.id())
        .ok_or_else(|| BybitSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        })?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BybitSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        }
    })?;

    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Bybit,
        spot.symbol().clone(),
        MarketProduct::Spot,
    );

    let assets = if base_asset.id() == quote_asset.id() {
        vec![base_asset]
    } else {
        vec![base_asset, quote_asset]
    };

    let listing_status = ListingStatusSnapshot::new(listing.clone(), observed_at, spot.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, None)
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    code: &AssetCode,
) -> Result<Asset, BybitSpotDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bybit, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BybitSpotDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BybitSpotDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
