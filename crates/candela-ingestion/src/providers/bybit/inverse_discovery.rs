//! Explicit mapping from normalized Bybit Inverse metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, ExchangeAssetReference,
        InstrumentListing, InstrumentTradingRules, ListingStatusSnapshot, MarketCatalog,
        OrderQuantityUnit, RulesRevision, TradingRulesError,
    },
    market::{AssetCode, ContractKind, DerivativeMarket, Exchange, MarginModel, MarketProduct},
    market_data::MarketTimestamp,
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::inverse::{BybitInverseContractKind, BybitInverseInstrument};

/// Errors mapping a Bybit Inverse contract into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BybitInverseDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Bybit asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Bybit is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The contract has no explicit settlement asset.
    #[error("Bybit Inverse contract {symbol} has no settlement asset")]
    MissingSettlementAsset {
        /// Exact provider symbol.
        symbol: String,
    },
    /// Inverse settlement must resolve to the underlying/base asset.
    #[error("Bybit Inverse contract {symbol} settles in an asset different from its base asset")]
    BaseSettlementMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The provider contract type cannot establish a supported lifecycle.
    #[error("Bybit Inverse contract {symbol} has unsupported contract type {provider_value}")]
    UnsupportedContractKind {
        /// Exact provider symbol.
        symbol: String,
        /// Original provider contract type and normalized category.
        provider_value: String,
    },
    /// The normalized quantity unit is not an explicit quote-denominated contract count.
    #[error("Bybit Inverse contract {symbol} has an unexpected order quantity unit")]
    UnexpectedQuantityUnit {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The normalized contract denomination does not match the quote asset.
    #[error("Bybit Inverse contract {symbol} quantity denomination does not match its quote asset")]
    QuantityDenominationMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The canonical derivative identity has not been registered.
    #[error("canonical Bybit Inverse contract {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Bybit exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The canonical contract size could not be constructed.
    #[error("invalid canonical Bybit Inverse contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid Bybit Inverse trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized Bybit Inverse contract into a canonical discovery record.
///
/// The catalog must already contain explicit Bybit asset-reference bindings and
/// the complete canonical derivative identity. Inverse contract quantities are
/// USD-denominated contract counts (one contract represents one USD); margin and
/// settlement are denominated in the underlying/base asset. Provider minimum-notional
/// and maximum-order constraints remain in the normalized provider model.
pub fn to_discovered_instrument(
    contract: &BybitInverseInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BybitInverseDiscoveryError> {
    let symbol = contract.symbol().as_str().to_owned();
    let base_asset = resolve_asset(catalog, contract.base_asset())?;
    let quote_asset = resolve_asset(catalog, contract.quote_asset())?;
    let settlement_code = contract.settlement_asset().ok_or_else(|| {
        BybitInverseDiscoveryError::MissingSettlementAsset {
            symbol: symbol.clone(),
        }
    })?;
    let settlement_asset = resolve_asset(catalog, settlement_code)?;

    if base_asset.id() != settlement_asset.id() {
        return Err(BybitInverseDiscoveryError::BaseSettlementMismatch { symbol });
    }

    let contract_kind = match (contract.contract_kind(), contract.expiry()) {
        (BybitInverseContractKind::Perpetual, None) => ContractKind::Perpetual,
        (BybitInverseContractKind::DatedFuture, Some(expiry)) => {
            ContractKind::DatedFuture { expiry }
        }
        (kind, _) => {
            return Err(BybitInverseDiscoveryError::UnsupportedContractKind {
                symbol,
                provider_value: format!("{} ({kind:?})", contract.provider_contract_type()),
            });
        }
    };

    let OrderQuantityUnit::Contracts(provider_size) = contract.order_quantity_unit() else {
        return Err(BybitInverseDiscoveryError::UnexpectedQuantityUnit { symbol });
    };
    if provider_size.asset() != contract.quote_asset() {
        return Err(BybitInverseDiscoveryError::QuantityDenominationMismatch { symbol });
    }

    let contract_size =
        CanonicalContractSize::new(provider_size.amount(), quote_asset.id().clone())?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        contract_kind.clone(),
        MarginModel::Inverse,
        settlement_asset.id().clone(),
        settlement_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || BybitInverseDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BybitInverseDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let derivative_market = DerivativeMarket::new(
        contract_kind,
        MarginModel::Inverse,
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
        assets.push(quote_asset);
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
) -> Result<Asset, BybitInverseDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bybit, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BybitInverseDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BybitInverseDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn build_trading_rules(
    contract: &BybitInverseInstrument,
    listing: &InstrumentListing,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<Option<InstrumentTradingRules>, BybitInverseDiscoveryError> {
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
        contract.order_quantity_unit().clone(),
        Some(lot_size_filter.minimum_quantity),
        None,
        contract.status(),
    )?))
}
