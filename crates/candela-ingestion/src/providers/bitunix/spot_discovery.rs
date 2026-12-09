//! Explicit mapping from normalized Bitunix Spot pairs into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, ExchangeAssetReference, InstrumentListing, ListingStatusSnapshot,
        MarketCatalog,
    },
    market::{Exchange, MarketProduct},
    market_data::MarketTimestamp,
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::spot::BitunixSpotPair;

/// Errors mapping a Bitunix Spot pair into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BitunixSpotDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Bitunix asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Bitunix is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical Spot pair has not been registered.
    #[error("canonical Bitunix Spot pair {base}/{quote} is not registered")]
    CanonicalSpotNotRegistered {
        /// Canonical base asset identity.
        base: AssetId,
        /// Canonical quote asset identity.
        quote: AssetId,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Bitunix exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
}

/// Converts one normalized Bitunix Spot pair into a canonical discovery record.
///
/// Bitunix base and quote tickers are opaque exchange references and must be
/// explicitly bound to canonical assets. The derived BASEQUOTE request symbol is
/// retained exactly. Precision arrays, decimal-place counts, and minimum-price
/// metadata are not converted into generic trading rules. The caller supplies
/// the observation timestamp for the independent listing-status snapshot.
pub fn to_discovered_instrument(
    pair: &BitunixSpotPair,
    catalog: &MarketCatalog,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BitunixSpotDiscoveryError> {
    let base_asset = resolve_asset(catalog, pair.base_asset())?;
    let quote_asset = resolve_asset(catalog, pair.quote_asset())?;
    let instrument_id = catalog
        .spot_instrument_id(base_asset.id(), quote_asset.id())
        .ok_or_else(|| BitunixSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        })?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BitunixSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        }
    })?;

    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Bitunix,
        pair.symbol().clone(),
        MarketProduct::Spot,
    );
    let assets = if base_asset.id() == quote_asset.id() {
        vec![base_asset]
    } else {
        vec![base_asset, quote_asset]
    };

    let listing_status = ListingStatusSnapshot::new(listing.clone(), observed_at, pair.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, None)
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    provider_code: &str,
) -> Result<Asset, BitunixSpotDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bitunix, provider_code)?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BitunixSpotDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BitunixSpotDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
