//! Explicit mapping from normalized BingX Spot metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, ExchangeAssetReference, InstrumentListing, InstrumentTradingRules,
        ListingStatusSnapshot, MarketCatalog, MinimumNotional, OrderQuantityUnit, RulesRevision,
        TradingRulesError,
    },
    market::{Exchange, MarketProduct},
    market_data::MarketTimestamp,
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::spot::BingxSpotInstrument;

/// Errors mapping a BingX Spot symbol into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BingxSpotDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("BingX asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by BingX is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical Spot pair has not been registered.
    #[error("canonical BingX Spot pair {base}/{quote} is not registered")]
    CanonicalSpotNotRegistered {
        /// Canonical base asset identity.
        base: AssetId,
        /// Canonical quote asset identity.
        quote: AssetId,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid BingX exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid BingX Spot trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized BingX Spot symbol into a canonical discovery record.
///
/// BingX provider ticker segments are opaque exchange references, not canonical
/// AssetCode values. Each segment must therefore resolve through an explicit
/// BingX asset-reference binding. Quantity rules use base-asset units and the
/// provider's minimum notional is denominated in the resolved quote asset.
pub fn to_discovered_instrument(
    spot: &BingxSpotInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BingxSpotDiscoveryError> {
    let base_asset = resolve_asset(catalog, spot.base_asset())?;
    let quote_asset = resolve_asset(catalog, spot.quote_asset())?;
    let instrument_id = catalog
        .spot_instrument_id(base_asset.id(), quote_asset.id())
        .ok_or_else(|| BingxSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        })?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BingxSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        }
    })?;

    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Bingx,
        spot.symbol().clone(),
        MarketProduct::Spot,
    );
    let minimum_notional =
        MinimumNotional::new(spot.minimum_notional(), quote_asset.code().clone());
    let trading_rules = InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        spot.price_tick(),
        spot.quantity_step(),
        OrderQuantityUnit::BaseAsset,
        Some(spot.minimum_quantity()),
        Some(minimum_notional),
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
    provider_code: &str,
) -> Result<Asset, BingxSpotDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bingx, provider_code)?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BingxSpotDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BingxSpotDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
