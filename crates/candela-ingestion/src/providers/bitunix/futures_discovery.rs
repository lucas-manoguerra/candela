//! Explicit mapping from normalized Bitunix linear futures metadata into canonical discovery records.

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

use super::futures::BitunixFuturesPair;

/// Errors mapping a Bitunix linear futures pair into an existing canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BitunixFuturesDiscoveryError {
    /// The provider symbol does not equal the documented concatenated base/quote pair.
    #[error("Bitunix futures symbol {symbol} does not match its base/quote metadata")]
    SymbolMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The currently supported Bitunix futures settlement model is USDT-margined.
    #[error(
        "Bitunix futures pair {symbol} has unsupported quote asset {quote_asset}; expected USDT"
    )]
    UnsupportedQuoteAsset {
        /// Exact provider symbol.
        symbol: String,
        /// Provider quote asset.
        quote_asset: String,
    },
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Bitunix asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Bitunix is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical linear perpetual identity has not been registered.
    #[error("canonical Bitunix linear perpetual {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Bitunix exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The canonical base-unit contract size could not be constructed.
    #[error("invalid canonical Bitunix futures contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The base-asset unit could not be represented exactly.
    #[error("invalid Bitunix futures base-asset unit: {0}")]
    InvalidVolume(#[from] VolumeError),
}

/// Converts one normalized Bitunix futures pair into a canonical discovery record.
///
/// Bitunix futures currently expose USDT-margined perpetual contracts. The
/// provider's minimum and maximum order volumes are denominated in base currency.
/// Precision fields are decimal-place counts, not increments, so no generic
/// trading-rules snapshot is created. A scheduled delist time is not an expiry.
/// The caller supplies the observation timestamp for the independent status snapshot.
pub fn to_discovered_instrument(
    pair: &BitunixFuturesPair,
    catalog: &MarketCatalog,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BitunixFuturesDiscoveryError> {
    let symbol = pair.symbol().as_str().to_owned();
    if symbol != format!("{}{}", pair.base_asset(), pair.quote_asset()) {
        return Err(BitunixFuturesDiscoveryError::SymbolMismatch { symbol });
    }
    if pair.quote_asset() != "USDT" {
        return Err(BitunixFuturesDiscoveryError::UnsupportedQuoteAsset {
            symbol,
            quote_asset: pair.quote_asset().to_owned(),
        });
    }

    let base_asset = resolve_asset(catalog, pair.base_asset())?;
    let quote_asset = resolve_asset(catalog, pair.quote_asset())?;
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
            || BitunixFuturesDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BitunixFuturesDiscoveryError::CanonicalDerivativeNotRegistered {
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
        Exchange::Bitunix,
        pair.symbol().clone(),
        MarketProduct::Derivative(derivative_market),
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
) -> Result<Asset, BitunixFuturesDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bitunix, provider_code)?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BitunixFuturesDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BitunixFuturesDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
