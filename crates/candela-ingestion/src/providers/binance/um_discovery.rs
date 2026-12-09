//! Explicit mapping from normalized Binance USD-M Futures metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, ExchangeAssetReference,
        InstrumentListing, InstrumentTradingRules, ListingStatusSnapshot, MarketCatalog,
        MinimumNotional, OrderQuantityUnit, RulesRevision, TradingRulesError,
    },
    market::{AssetCode, ContractKind, DerivativeMarket, Exchange, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Volume, VolumeError},
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::um_futures::{BinanceUmContractKind, BinanceUmFuturesInstrument};

/// Errors mapping a Binance USD-M contract into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BinanceUmDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Binance asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Binance is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// USD-M margin and quote assets must resolve to the same canonical identity.
    #[error("Binance USD-M contract {symbol} has a margin asset different from its quote asset")]
    QuoteMarginMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The contract type cannot be represented by the canonical lifecycle model.
    #[error("Binance USD-M contract {symbol} has unsupported contract type {provider_value}")]
    UnsupportedContractKind {
        /// Exact provider symbol.
        symbol: String,
        /// Original provider contract type and normalized value.
        provider_value: String,
    },
    /// A dated contract has no exact delivery instant.
    #[error("Binance USD-M dated contract {symbol} has no delivery date")]
    MissingDeliveryDate {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The canonical derivative identity has not been registered.
    #[error("canonical Binance USD-M contract {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Binance exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The canonical contract size could not be constructed.
    #[error("invalid canonical Binance USD-M contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The fixed base-unit contract size could not be represented exactly.
    #[error("invalid canonical Binance USD-M base quantity: {0}")]
    InvalidVolume(#[from] VolumeError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid Binance USD-M trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized Binance USD-M contract into a canonical discovery record.
///
/// The catalog must already contain explicit Binance asset-reference bindings and
/// the complete canonical derivative identity. USD-M quantities are expressed in
/// base-asset units; margin and settlement use the quote asset. The adapter rejects
/// PERPETUAL_DELIVERING because the current canonical lifecycle model cannot
/// represent that delivery phase without losing provider semantics.
pub fn to_discovered_instrument(
    contract: &BinanceUmFuturesInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BinanceUmDiscoveryError> {
    let symbol = contract.symbol().as_str().to_owned();
    let base_asset = resolve_asset(catalog, contract.base_asset())?;
    let quote_asset = resolve_asset(catalog, contract.quote_asset())?;
    let margin_asset = resolve_asset(catalog, contract.margin_asset())?;

    if quote_asset.id() != margin_asset.id() {
        return Err(BinanceUmDiscoveryError::QuoteMarginMismatch { symbol });
    }

    let contract_kind = match contract.contract_kind() {
        Some(BinanceUmContractKind::Perpetual) => ContractKind::Perpetual,
        Some(
            BinanceUmContractKind::CurrentMonth
            | BinanceUmContractKind::NextMonth
            | BinanceUmContractKind::CurrentQuarter
            | BinanceUmContractKind::NextQuarter,
        ) => ContractKind::DatedFuture {
            expiry: contract.delivery_date().ok_or_else(|| {
                BinanceUmDiscoveryError::MissingDeliveryDate {
                    symbol: symbol.clone(),
                }
            })?,
        },
        kind => {
            return Err(BinanceUmDiscoveryError::UnsupportedContractKind {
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
        margin_asset.id().clone(),
        margin_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || BinanceUmDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BinanceUmDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let derivative_market = DerivativeMarket::new(
        contract_kind,
        MarginModel::Linear,
        margin_asset.code().clone(),
        margin_asset.code().clone(),
    );
    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Binance,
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
) -> Result<Asset, BinanceUmDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Binance, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BinanceUmDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BinanceUmDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn build_trading_rules(
    contract: &BinanceUmFuturesInstrument,
    listing: &InstrumentListing,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<Option<InstrumentTradingRules>, BinanceUmDiscoveryError> {
    let (Some(price_filter), Some(lot_size)) = (contract.price_filter(), contract.lot_size())
    else {
        return Ok(None);
    };
    let (Some(price_increment), Some(quantity_increment)) =
        (price_filter.tick_size, lot_size.step_size)
    else {
        return Ok(None);
    };
    let minimum_notional = contract
        .minimum_notional()
        .map(|value| MinimumNotional::new(value, contract.notional_asset().clone()));

    Ok(Some(InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        price_increment,
        quantity_increment,
        OrderQuantityUnit::BaseAsset,
        Some(lot_size.minimum_quantity),
        minimum_notional,
        contract.status(),
    )?))
}
