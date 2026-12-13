//! Explicit mapping from normalized OKX SWAP/FUTURES metadata into canonical discovery records.

use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, ExchangeAssetReference,
        InstrumentListing, InstrumentTradingRules, ListingStatusSnapshot, MarketCatalog,
        OrderQuantityUnit, RulesRevision, TradingRulesError,
    },
    market::{AssetCode, Exchange, MarginModel},
    market_data::{MarketTimestamp, Volume, VolumeError},
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::derivatives::OkxDerivativeInstrument;

/// Errors mapping an OKX derivative into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum OkxDerivativeDiscoveryError {
    /// The provider underlying is not an exact two-asset pair.
    #[error("OKX underlying {underlying} is not a recognized BASE-QUOTE pair")]
    InvalidUnderlying {
        /// Exact provider underlying string.
        underlying: String,
    },
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("OKX asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by OKX is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The provider contract type is not recognized as linear or inverse.
    #[error("OKX derivative {symbol} has unsupported contract type {provider_value}")]
    UnsupportedMarginModel {
        /// Exact provider instrument ID.
        symbol: String,
        /// Original provider contract type.
        provider_value: String,
    },
    /// The provider settlement currency is inconsistent with the payoff model.
    #[error("OKX derivative {symbol} settlement currency is inconsistent with its margin model")]
    SettlementAssetMismatch {
        /// Exact provider instrument ID.
        symbol: String,
    },
    /// The contract face-value denomination is inconsistent with its payoff model.
    #[error(
        "OKX derivative {symbol} contract value denomination is inconsistent with its margin model"
    )]
    ContractValueDenominationMismatch {
        /// Exact provider instrument ID.
        symbol: String,
    },
    /// A non-unit multiplier cannot yet be represented as a separate canonical term.
    #[error("OKX derivative {symbol} has unsupported non-unit contract multiplier {multiplier}")]
    UnsupportedContractMultiplier {
        /// Exact provider instrument ID.
        symbol: String,
        /// Original provider multiplier.
        multiplier: String,
    },
    /// The canonical derivative identity has not been registered.
    #[error("canonical OKX derivative {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider instrument ID.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid OKX exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The provider multiplier could not be parsed as an exact positive decimal.
    #[error("invalid OKX contract multiplier: {0}")]
    InvalidMultiplier(#[from] VolumeError),
    /// The canonical contract size could not be constructed.
    #[error("invalid canonical OKX contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid OKX derivative trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized OKX derivative into a canonical discovery record.
///
/// The provider's documented BASE-QUOTE underlying pair is used only to obtain
/// exchange asset codes; both assets must still have explicit OKX bindings. The
/// exact ctVal denomination is checked against the linear/inverse payoff model.
/// Non-unit ctMult values fail closed because the canonical contract model does
/// not yet retain ctMult as an independent identity term.
pub fn to_discovered_instrument(
    contract: &OkxDerivativeInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, OkxDerivativeDiscoveryError> {
    let symbol = contract.instrument_id().as_str().to_owned();
    let (base_code, quote_code) = parse_underlying(contract.underlying())?;
    let base_asset = resolve_asset(catalog, &base_code)?;
    let quote_asset = resolve_asset(catalog, &quote_code)?;
    let settlement_asset = resolve_asset(catalog, contract.settlement_asset())?;
    let denomination_asset = resolve_asset(catalog, contract.contract_value().asset())?;

    let margin_model = contract.margin_model().ok_or_else(|| {
        OkxDerivativeDiscoveryError::UnsupportedMarginModel {
            symbol: symbol.clone(),
            provider_value: contract.provider_contract_type().to_owned(),
        }
    })?;

    let expected_settlement = match margin_model {
        MarginModel::Linear => quote_asset.id(),
        MarginModel::Inverse => base_asset.id(),
    };
    let expected_denomination = match margin_model {
        MarginModel::Linear => base_asset.id(),
        MarginModel::Inverse => quote_asset.id(),
    };
    if settlement_asset.id() != expected_settlement {
        return Err(OkxDerivativeDiscoveryError::SettlementAssetMismatch { symbol });
    }
    if denomination_asset.id() != expected_denomination {
        return Err(OkxDerivativeDiscoveryError::ContractValueDenominationMismatch { symbol });
    }

    if let Some(multiplier) = contract.contract_multiplier() {
        let parsed = Volume::from_str(multiplier)?;
        if parsed != Volume::from_str("1")? {
            return Err(OkxDerivativeDiscoveryError::UnsupportedContractMultiplier {
                symbol,
                multiplier: multiplier.to_owned(),
            });
        }
    }

    let contract_size = CanonicalContractSize::new(
        contract.contract_value().amount(),
        denomination_asset.id().clone(),
    )?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        contract.contract_kind().clone(),
        margin_model,
        settlement_asset.id().clone(),
        settlement_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || OkxDerivativeDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        OkxDerivativeDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let product = contract.market_product().ok_or_else(|| {
        OkxDerivativeDiscoveryError::UnsupportedMarginModel {
            symbol: symbol.clone(),
            provider_value: contract.provider_contract_type().to_owned(),
        }
    })?;
    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Okx,
        contract.instrument_id().clone(),
        product,
    );
    let trading_rules = InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        contract.price_tick(),
        contract.quantity_step(),
        OrderQuantityUnit::Contracts(contract.contract_value().clone()),
        Some(contract.minimum_quantity()),
        None,
        contract.status(),
    )?;

    let mut assets = vec![base_asset.clone()];
    push_unique_asset(&mut assets, quote_asset);
    push_unique_asset(&mut assets, settlement_asset);
    push_unique_asset(&mut assets, denomination_asset);

    let listing_status =
        ListingStatusSnapshot::new(listing.clone(), observed_at, contract.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, Some(trading_rules))
            .with_listing_status(listing_status),
    )
}

fn parse_underlying(
    underlying: &str,
) -> Result<(AssetCode, AssetCode), OkxDerivativeDiscoveryError> {
    let mut parts = underlying.split('-');
    let Some(base) = parts.next() else {
        return Err(invalid_underlying(underlying));
    };
    let Some(quote) = parts.next() else {
        return Err(invalid_underlying(underlying));
    };
    if parts.next().is_some() {
        return Err(invalid_underlying(underlying));
    }
    let base = AssetCode::new(base).map_err(|_| invalid_underlying(underlying))?;
    let quote = AssetCode::new(quote).map_err(|_| invalid_underlying(underlying))?;
    Ok((base, quote))
}

fn invalid_underlying(underlying: &str) -> OkxDerivativeDiscoveryError {
    OkxDerivativeDiscoveryError::InvalidUnderlying {
        underlying: underlying.to_owned(),
    }
}

fn resolve_asset(
    catalog: &MarketCatalog,
    code: &AssetCode,
) -> Result<Asset, OkxDerivativeDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Okx, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| OkxDerivativeDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| OkxDerivativeDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn push_unique_asset(assets: &mut Vec<Asset>, asset: Asset) {
    if !assets.iter().any(|existing| existing.id() == asset.id()) {
        assets.push(asset);
    }
}
