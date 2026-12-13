//! Explicit mapping from normalized BingX USD-M perpetual metadata into canonical discovery records.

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

use super::usdm::BingxUsdmContract;

/// Errors mapping a BingX USD-M perpetual contract into an existing canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BingxUsdmDiscoveryError {
    /// The provider symbol is not an exact BASE-QUOTE pair.
    #[error("BingX USD-M symbol {symbol} is not a recognized BASE-QUOTE pair")]
    InvalidSymbol {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The symbol base and explicit provider base asset do not resolve identically.
    #[error("BingX USD-M symbol {symbol} base asset differs from its contract metadata")]
    BaseAssetMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The symbol quote and explicit provider settlement asset do not resolve identically.
    #[error("BingX USD-M symbol {symbol} quote asset differs from its settlement asset")]
    QuoteSettlementMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("BingX asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by BingX is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The canonical perpetual derivative identity has not been registered.
    #[error("canonical BingX USD-M perpetual {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid BingX exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The canonical base-unit contract size could not be constructed.
    #[error("invalid canonical BingX USD-M contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The base-asset unit could not be represented exactly.
    #[error("invalid BingX USD-M base-asset unit: {0}")]
    InvalidVolume(#[from] VolumeError),
}

/// Converts one normalized BingX USD-M contract into a canonical discovery record.
///
/// BingX documents order quantity and minimum quantity in base-asset units. The
/// provider's size field is retained without assigning it a conversion multiplier.
/// Precision fields are decimal-place counts, not tick or step increments, so this
/// adapter intentionally creates no generic trading-rules snapshot. The caller
/// supplies the observation timestamp used for the independent listing-status snapshot.
pub fn to_discovered_instrument(
    contract: &BingxUsdmContract,
    catalog: &MarketCatalog,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BingxUsdmDiscoveryError> {
    let symbol = contract.symbol().as_str().to_owned();
    let (symbol_base, symbol_quote) = parse_symbol(contract.symbol().as_str())?;
    let base_asset = resolve_asset(catalog, contract.base_asset().as_str())?;
    let symbol_base_asset = resolve_asset(catalog, symbol_base)?;
    let quote_asset = resolve_asset(catalog, symbol_quote)?;
    let settlement_asset = resolve_asset(catalog, contract.settlement_asset().as_str())?;

    if base_asset.id() != symbol_base_asset.id() {
        return Err(BingxUsdmDiscoveryError::BaseAssetMismatch { symbol });
    }
    if quote_asset.id() != settlement_asset.id() {
        return Err(BingxUsdmDiscoveryError::QuoteSettlementMismatch { symbol });
    }

    let contract_size =
        CanonicalContractSize::new(Volume::from_str("1")?, base_asset.id().clone())?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        ContractKind::Perpetual,
        MarginModel::Linear,
        settlement_asset.id().clone(),
        settlement_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || BingxUsdmDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BingxUsdmDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let derivative_market = DerivativeMarket::new(
        ContractKind::Perpetual,
        MarginModel::Linear,
        settlement_asset.code().clone(),
        settlement_asset.code().clone(),
    );
    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Bingx,
        contract.symbol().clone(),
        MarketProduct::Derivative(derivative_market),
    );

    let mut assets = vec![base_asset.clone()];
    push_unique_asset(&mut assets, quote_asset);
    push_unique_asset(&mut assets, settlement_asset);

    let listing_status =
        ListingStatusSnapshot::new(listing.clone(), observed_at, contract.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, None)
            .with_listing_status(listing_status),
    )
}

fn parse_symbol(symbol: &str) -> Result<(&str, &str), BingxUsdmDiscoveryError> {
    let mut parts = symbol.split('-');
    let Some(base) = parts.next() else {
        return Err(invalid_symbol(symbol));
    };
    let Some(quote) = parts.next() else {
        return Err(invalid_symbol(symbol));
    };
    if base.is_empty() || quote.is_empty() || parts.next().is_some() {
        return Err(invalid_symbol(symbol));
    }
    Ok((base, quote))
}

fn invalid_symbol(symbol: &str) -> BingxUsdmDiscoveryError {
    BingxUsdmDiscoveryError::InvalidSymbol {
        symbol: symbol.to_owned(),
    }
}

fn resolve_asset(
    catalog: &MarketCatalog,
    provider_code: &str,
) -> Result<Asset, BingxUsdmDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bingx, provider_code)?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BingxUsdmDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BingxUsdmDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn push_unique_asset(assets: &mut Vec<Asset>, asset: Asset) {
    if !assets.iter().any(|existing| existing.id() == asset.id()) {
        assets.push(asset);
    }
}
