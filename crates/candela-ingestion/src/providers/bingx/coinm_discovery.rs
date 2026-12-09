//! Explicit mapping from normalized BingX Coin-M metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, ExchangeAssetReference,
        InstrumentListing, ListingStatusSnapshot, MarketCatalog,
    },
    market::{ContractKind, DerivativeMarket, Exchange, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Volume},
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::coinm::BingxCoinmContract;

/// Errors mapping a BingX Coin-M contract into an existing canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BingxCoinmDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("BingX asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by BingX is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// Coin-M settlement must resolve to the underlying/base asset.
    #[error("BingX Coin-M contract {symbol} settlement asset differs from its base asset")]
    BaseSettlementMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The canonical inverse perpetual identity has not been registered.
    #[error(
        "canonical BingX Coin-M perpetual {symbol} is not registered for the supplied contract value"
    )]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid BingX exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The supplied per-contract face value could not be represented as a positive size.
    #[error("invalid BingX Coin-M contract value: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
}

/// Converts one normalized BingX Coin-M contract into a canonical discovery record.
///
/// The caller must provide the exact, verified USD face value represented by one
/// contract. BingX's public contracts endpoint does not expose that value and it
/// varies by symbol (for example, BTC-USD and ETH-USD have different face values).
/// The supplied value is denominated in the contract's USD quote asset.
///
/// Coin-M uses the base asset for margin and settlement, while order quantities
/// count contracts. No generic trading-rules snapshot is emitted because
/// pricePrecision is a decimal-place count, not an exact price tick; minQty and
/// minimum USD values remain available in the normalized provider model. The caller
/// supplies the observation timestamp used for the independent listing-status snapshot.
pub fn to_discovered_instrument(
    contract: &BingxCoinmContract,
    catalog: &MarketCatalog,
    contract_value_usd: Volume,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BingxCoinmDiscoveryError> {
    let symbol = contract.symbol().as_str().to_owned();
    let base_asset = resolve_asset(catalog, contract.base_asset().as_str())?;
    let quote_asset = resolve_asset(catalog, contract.quote_asset().as_str())?;
    let settlement_asset = resolve_asset(catalog, contract.settlement_asset().as_str())?;

    if base_asset.id() != settlement_asset.id() {
        return Err(BingxCoinmDiscoveryError::BaseSettlementMismatch { symbol });
    }

    let contract_size = CanonicalContractSize::new(contract_value_usd, quote_asset.id().clone())?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        ContractKind::Perpetual,
        MarginModel::Inverse,
        base_asset.id().clone(),
        settlement_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || BingxCoinmDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BingxCoinmDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let derivative_market = DerivativeMarket::new(
        ContractKind::Perpetual,
        MarginModel::Inverse,
        base_asset.code().clone(),
        settlement_asset.code().clone(),
    );
    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Bingx,
        contract.symbol().clone(),
        MarketProduct::Derivative(derivative_market),
    );
    let mut assets = vec![base_asset.clone()];
    if quote_asset.id() != base_asset.id() {
        assets.push(quote_asset);
    }

    let listing_status =
        ListingStatusSnapshot::new(listing.clone(), observed_at, contract.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, None)
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    provider_code: &str,
) -> Result<Asset, BingxCoinmDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bingx, provider_code)?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BingxCoinmDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BingxCoinmDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}
