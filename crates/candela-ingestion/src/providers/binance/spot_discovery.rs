//! Explicit mapping from normalized Binance Spot metadata into canonical discovery records.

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

use super::spot::BinanceSpotInstrument;

/// Errors mapping a Binance Spot instrument into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BinanceSpotDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Binance asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Binance is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical Spot pair has not been registered.
    #[error("canonical Binance Spot pair {base}/{quote} is not registered")]
    CanonicalSpotNotRegistered {
        /// Canonical base asset identity.
        base: AssetId,
        /// Canonical quote asset identity.
        quote: AssetId,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Binance exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid Binance Spot trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized Binance Spot instrument into a canonical discovery record.
///
/// The catalog must already contain explicit Binance asset-reference bindings and
/// the canonical Spot identity. This function never creates IDs or falls back to
/// ticker matching. Generic rules are emitted only when both price and standard
/// limit-order quantity increments are available. Binance notional filters remain
/// provider-specific because their kind and market-order applicability cannot be
/// represented by the current generic minimum-notional field.
pub fn to_discovered_instrument(
    spot: &BinanceSpotInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BinanceSpotDiscoveryError> {
    let base_asset = resolve_asset(catalog, spot.base_asset())?;
    let quote_asset = resolve_asset(catalog, spot.quote_asset())?;
    let instrument_id = catalog
        .spot_instrument_id(base_asset.id(), quote_asset.id())
        .ok_or_else(|| BinanceSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        })?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BinanceSpotDiscoveryError::CanonicalSpotNotRegistered {
            base: base_asset.id().clone(),
            quote: quote_asset.id().clone(),
        }
    })?;

    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Binance,
        spot.symbol().clone(),
        MarketProduct::Spot,
    );
    let trading_rules = build_trading_rules(spot, &listing, revision, observed_at)?;

    let assets = if base_asset.id() == quote_asset.id() {
        vec![base_asset]
    } else {
        vec![base_asset, quote_asset]
    };

    let listing_status = ListingStatusSnapshot::new(listing.clone(), observed_at, spot.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, trading_rules)
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    code: &AssetCode,
) -> Result<Asset, BinanceSpotDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Binance, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BinanceSpotDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BinanceSpotDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn build_trading_rules(
    spot: &BinanceSpotInstrument,
    listing: &InstrumentListing,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<Option<InstrumentTradingRules>, BinanceSpotDiscoveryError> {
    let (Some(price_increment), Some(quantity_increment)) =
        (spot.price_increment(), spot.quantity_increment())
    else {
        return Ok(None);
    };

    Ok(Some(InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        price_increment,
        quantity_increment,
        OrderQuantityUnit::BaseAsset,
        spot.minimum_quantity(),
        None,
        spot.status(),
    )?))
}
