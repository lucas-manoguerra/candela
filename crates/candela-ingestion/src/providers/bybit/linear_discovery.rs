//! Explicit mapping from normalized Bybit Linear metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, ExchangeAssetReference,
        InstrumentListing, InstrumentTradingRules, ListingStatusSnapshot, MarketCatalog,
        OrderQuantityUnit, RulesRevision, TradingRulesError,
    },
    market::{AssetCode, ContractKind, DerivativeMarket, Exchange, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Volume, VolumeError},
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::linear::{BybitLinearContractKind, BybitLinearInstrument};

/// Errors mapping a Bybit Linear contract into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BybitLinearDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Bybit asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Bybit is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The contract has no explicit settlement asset.
    #[error("Bybit Linear contract {symbol} has no settlement asset")]
    MissingSettlementAsset {
        /// Exact provider symbol.
        symbol: String,
    },
    /// USD-M quote and settlement assets differ.
    #[error(
        "Bybit Linear USD-M contract {symbol} has a settlement asset different from its quote asset"
    )]
    QuoteSettlementMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The provider contract type cannot establish a supported lifecycle.
    #[error("Bybit Linear contract {symbol} has unsupported contract type {provider_value}")]
    UnsupportedContractKind {
        /// Exact provider symbol.
        symbol: String,
        /// Original provider contract type and normalized category.
        provider_value: String,
    },
    /// The canonical derivative identity has not been registered.
    #[error("canonical Bybit Linear contract {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Bybit exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The canonical contract size could not be constructed.
    #[error("invalid canonical Bybit Linear contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The fixed base-unit contract size could not be represented exactly.
    #[error("invalid canonical Bybit Linear base quantity: {0}")]
    InvalidVolume(#[from] VolumeError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid Bybit Linear trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized Bybit Linear contract into a canonical discovery record.
///
/// The catalog must already contain explicit Bybit asset-reference bindings and
/// the complete canonical derivative identity. Linear quantities are denominated
/// in base-coin units. Provider minimum-notional and maximum-order constraints are
/// retained by the normalized provider model; the generic rules snapshot contains
/// only price tick, quantity step, minimum quantity, and lifecycle status.
pub fn to_discovered_instrument(
    contract: &BybitLinearInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BybitLinearDiscoveryError> {
    let symbol = contract.symbol().as_str().to_owned();
    let base_asset = resolve_asset(catalog, contract.base_asset())?;
    let quote_asset = resolve_asset(catalog, contract.quote_asset())?;
    let settlement_code = contract.settlement_asset().ok_or_else(|| {
        BybitLinearDiscoveryError::MissingSettlementAsset {
            symbol: symbol.clone(),
        }
    })?;
    let settlement_asset = resolve_asset(catalog, settlement_code)?;

    if quote_asset.id() != settlement_asset.id() {
        return Err(BybitLinearDiscoveryError::QuoteSettlementMismatch { symbol });
    }

    let contract_kind = match (contract.contract_kind(), contract.expiry()) {
        (BybitLinearContractKind::Perpetual, None) => ContractKind::Perpetual,
        (BybitLinearContractKind::DatedFuture, Some(expiry)) => {
            ContractKind::DatedFuture { expiry }
        }
        (kind, _) => {
            return Err(BybitLinearDiscoveryError::UnsupportedContractKind {
                symbol,
                provider_value: format!("{} ({kind:?})", contract.provider_contract_type()),
            });
        }
    };

    let contract_size =
        CanonicalContractSize::new(Volume::from_scaled(1, 0)?, base_asset.id().clone())?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        contract_kind.clone(),
        MarginModel::Linear,
        settlement_asset.id().clone(),
        settlement_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || BybitLinearDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BybitLinearDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let derivative_market = DerivativeMarket::new(
        contract_kind,
        MarginModel::Linear,
        settlement_asset.code().clone(),
        settlement_asset.code().clone(),
    );
    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Bybit,
        contract.symbol().clone(),
        MarketProduct::Derivative(derivative_market),
    );
    let trading_rules = build_trading_rules(contract, &listing, revision, observed_at)?;

    let mut assets = vec![base_asset.clone()];
    if quote_asset.id() != base_asset.id() {
        assets.push(quote_asset.clone());
    }
    if settlement_asset.id() != base_asset.id() && settlement_asset.id() != quote_asset.id() {
        assets.push(settlement_asset);
    }

    let listing_status =
        ListingStatusSnapshot::new(listing.clone(), observed_at, contract.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, trading_rules)
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    code: &AssetCode,
) -> Result<Asset, BybitLinearDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bybit, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BybitLinearDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BybitLinearDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn build_trading_rules(
    contract: &BybitLinearInstrument,
    listing: &InstrumentListing,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<Option<InstrumentTradingRules>, BybitLinearDiscoveryError> {
    let (Some(price_filter), Some(lot_size_filter)) =
        (contract.price_filter(), contract.lot_size_filter())
    else {
        return Ok(None);
    };

    Ok(Some(InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        price_filter.tick_size,
        lot_size_filter.quantity_step,
        OrderQuantityUnit::BaseAsset,
        Some(lot_size_filter.minimum_quantity),
        None,
        contract.status(),
    )?))
}
