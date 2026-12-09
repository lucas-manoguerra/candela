//! Explicit mapping from normalized Binance COIN-M Futures metadata into canonical discovery records.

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

use super::coinm_futures::BinanceCoinmFuturesInstrument;

/// Errors mapping a Binance COIN-M contract into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BinanceCoinmDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Binance asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Binance is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The normalized contract multiplier is not denominated in the quote asset.
    #[error(
        "Binance COIN-M contract {symbol} multiplier denomination does not match its quote asset"
    )]
    ContractDenominationMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The contract type cannot be represented by the canonical lifecycle model.
    #[error("Binance COIN-M contract {symbol} has unsupported contract type {provider_value}")]
    UnsupportedContractKind {
        /// Exact provider symbol.
        symbol: String,
        /// Original provider contract type.
        provider_value: String,
    },
    /// A dated contract has no exact delivery instant.
    #[error("Binance COIN-M dated contract {symbol} has no delivery date")]
    MissingDeliveryDate {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The canonical derivative identity has not been registered.
    #[error("canonical Binance COIN-M contract {symbol} is not registered")]
    CanonicalDerivativeNotRegistered {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The exchange asset reference could not be represented.
    #[error("invalid Binance exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The canonical contract size could not be constructed.
    #[error("invalid canonical Binance COIN-M contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid Binance COIN-M trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized Binance COIN-M contract into a canonical discovery record.
///
/// The catalog must already contain explicit Binance asset-reference bindings and
/// the complete canonical derivative identity. COIN-M quantities count contracts;
/// the exact quote-denominated multiplier is retained in both canonical identity
/// and trading rules. The provider's margin asset is modeled independently from
/// the underlying settlement asset, which remains the base asset for inverse PnL.
pub fn to_discovered_instrument(
    contract: &BinanceCoinmFuturesInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BinanceCoinmDiscoveryError> {
    let symbol = contract.symbol().as_str().to_owned();
    let base_asset = resolve_asset(catalog, contract.base_asset())?;
    let quote_asset = resolve_asset(catalog, contract.quote_asset())?;
    let margin_asset = resolve_asset(catalog, contract.margin_asset())?;

    if contract.contract_size().asset() != contract.quote_asset() {
        return Err(BinanceCoinmDiscoveryError::ContractDenominationMismatch { symbol });
    }

    let contract_kind = match contract.contract_type() {
        "PERPETUAL" => ContractKind::Perpetual,
        "CURRENT_QUARTER" | "NEXT_QUARTER" => ContractKind::DatedFuture {
            expiry: contract.delivery_date().ok_or_else(|| {
                BinanceCoinmDiscoveryError::MissingDeliveryDate {
                    symbol: symbol.clone(),
                }
            })?,
        },
        provider_value => {
            return Err(BinanceCoinmDiscoveryError::UnsupportedContractKind {
                symbol,
                provider_value: provider_value.to_owned(),
            });
        }
    };

    let contract_size =
        CanonicalContractSize::new(contract.contract_size().amount(), quote_asset.id().clone())?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        contract_kind.clone(),
        MarginModel::Inverse,
        margin_asset.id().clone(),
        base_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(
            || BinanceCoinmDiscoveryError::CanonicalDerivativeNotRegistered {
                symbol: symbol.clone(),
            },
        )?;
    let canonical_instrument = catalog.instrument(instrument_id).cloned().ok_or_else(|| {
        BinanceCoinmDiscoveryError::CanonicalDerivativeNotRegistered {
            symbol: symbol.clone(),
        }
    })?;

    let derivative_market = DerivativeMarket::new(
        contract_kind,
        MarginModel::Inverse,
        margin_asset.code().clone(),
        base_asset.code().clone(),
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
    if margin_asset.id() != base_asset.id()
        && !assets.iter().any(|asset| asset.id() == margin_asset.id())
    {
        assets.push(margin_asset);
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
) -> Result<Asset, BinanceCoinmDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Binance, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BinanceCoinmDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BinanceCoinmDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn build_trading_rules(
    contract: &BinanceCoinmFuturesInstrument,
    listing: &InstrumentListing,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<Option<InstrumentTradingRules>, BinanceCoinmDiscoveryError> {
    let (Some(price_filter), Some(lot_size)) = (contract.price_filter(), contract.lot_size())
    else {
        return Ok(None);
    };
    let (Some(price_increment), Some(quantity_increment)) =
        (price_filter.tick_size, lot_size.step_size)
    else {
        return Ok(None);
    };

    Ok(Some(InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        price_increment,
        quantity_increment,
        OrderQuantityUnit::Contracts(contract.contract_size().clone()),
        Some(lot_size.minimum_quantity),
        None,
        contract.status(),
    )?))
}
