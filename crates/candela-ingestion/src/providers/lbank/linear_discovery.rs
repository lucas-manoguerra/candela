//! Explicit mapping from normalized LBank V3 Linear metadata into canonical discovery records.

use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, ExchangeAssetReference,
        InstrumentListing, ListingStatusSnapshot, MarketCatalog,
    },
    market::{ContractKind, DerivativeMarket, Exchange, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Volume, VolumeError},
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::linear::LbankLinearInstrument;

/// Errors mapping an LBank Linear instrument into an existing canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum LbankLinearDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("LBank asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by LBank is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical linear perpetual identity has not been registered.
    #[error("canonical LBank linear perpetual {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid LBank exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The canonical base-unit contract size could not be constructed.
    #[error("invalid canonical LBank Linear contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The base-asset unit could not be represented exactly.
    #[error("invalid LBank Linear base-asset unit: {0}")]
    InvalidVolume(#[from] VolumeError),
}

/// Converts one normalized LBank Linear instrument into a canonical discovery record.
///
/// Current LBank V3 documentation identifies the Linear product as perpetual,
/// documents quantityPrecision as an exact decimal increment, and shows order and
/// position quantities in base-asset units. The linear payoff and settlement use
/// the quote asset. PricePrecision is not a documented tick and minOrderAmount
/// has no declared denomination, so no generic trading-rules snapshot is created.
/// The caller supplies the observation timestamp for the independent status snapshot.
pub fn to_discovered_instrument(
    linear: &LbankLinearInstrument,
    catalog: &MarketCatalog,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, LbankLinearDiscoveryError> {
    let symbol = linear.symbol().as_str().to_owned();
    let base_asset = resolve_asset(catalog, linear.base_asset())?;
    let quote_asset = resolve_asset(catalog, linear.quote_asset())?;
    let contract_size =
        CanonicalContractSize::new(Volume::from_str("1")?, base_asset.id().clone())?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        ContractKind::Perpetual,
        MarginModel::Linear,
        quote_asset.id().clone(),
        quote_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || LbankLinearDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        LbankLinearDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let derivative_market = DerivativeMarket::new(
        ContractKind::Perpetual,
        MarginModel::Linear,
        quote_asset.code().clone(),
        quote_asset.code().clone(),
    );
    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Lbank,
        linear.symbol().clone(),
        MarketProduct::Derivative(derivative_market),
    );
    let assets = if base_asset.id() == quote_asset.id() {
        vec![base_asset]
    } else {
        vec![base_asset, quote_asset]
    };

    let listing_status = ListingStatusSnapshot::new(listing.clone(), observed_at, linear.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, None)
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    code: &candela_domain::market::AssetCode,
) -> Result<Asset, LbankLinearDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Lbank, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| LbankLinearDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| LbankLinearDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
