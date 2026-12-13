//! Explicit mapping from normalized LBank V3 Spot metadata into canonical discovery records.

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

use super::spot::LbankSpotInstrument;

/// Errors mapping an LBank Spot symbol into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum LbankSpotDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("LBank asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by LBank is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical Spot pair has not been registered.
    #[error("canonical LBank Spot pair {base}/{quote} is not registered")]
    CanonicalSpotNotRegistered {
        /// Canonical base asset identity.
        base: AssetId,
        /// Canonical quote asset identity.
        quote: AssetId,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid LBank exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
}

/// Converts one normalized LBank Spot instrument into a canonical discovery record.
///
/// The exact provider symbol and base/quote asset codes are retained. LBank's
/// quantityPrecision is a documented base-quantity increment, but pricePrecision
/// is not a documented tick size and minOrderAmount has no documented denomination.
/// Consequently this adapter deliberately creates no generic trading-rules snapshot.
/// The caller supplies the observation timestamp for the independent status snapshot.
pub fn to_discovered_instrument(
    spot: &LbankSpotInstrument,
    catalog: &MarketCatalog,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, LbankSpotDiscoveryError> {
    let base_asset = resolve_asset(catalog, spot.base_asset())?;
    let quote_asset = resolve_asset(catalog, spot.quote_asset())?;
    let instrument_id = catalog
        .spot_instrument_id(base_asset.id(), quote_asset.id())
        .ok_or_else(|| LbankSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        })?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        LbankSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        }
    })?;

    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Lbank,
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
    code: &candela_domain::market::AssetCode,
) -> Result<Asset, LbankSpotDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Lbank, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| LbankSpotDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| LbankSpotDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
