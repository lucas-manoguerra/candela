//! Explicit mapping from normalized Bybit Options metadata into canonical discovery records.

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, ExchangeAssetReference,
        InstrumentListing, InstrumentTradingRules, ListingStatusSnapshot, MarketCatalog,
        RulesRevision, TradingRulesError,
    },
    market::{
        AssetCode, ContractKind, DerivativeMarket, DerivativeOptionType, Exchange, MarginModel,
        OptionContractTerms, OptionExerciseStyle, OptionSettlementStyle, StrikePrice,
        StrikePriceError,
    },
    market_data::{MarketTimestamp, Volume, VolumeError},
};
use thiserror::Error;

use crate::market_discovery::DiscoveredInstrument;

use super::option::{BybitOptionInstrument, BybitOptionType};

/// Errors mapping a Bybit option into an already registered canonical market.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BybitOptionDiscoveryError {
    /// The provider's exact asset reference has no explicit canonical binding.
    #[error("Bybit asset reference {0} has no canonical binding")]
    UnboundAsset(ExchangeAssetReference),
    /// A binding points to an asset that is not present in the catalog.
    #[error("canonical asset {0} referenced by Bybit is missing from the catalog")]
    MissingAssetMetadata(AssetId),
    /// The option does not expose an explicit settlement asset.
    #[error("Bybit option {symbol} has no settlement asset")]
    MissingSettlementAsset {
        /// Exact provider symbol.
        symbol: String,
    },
    /// Quote and settlement assets differ; the supported quote-denominated model is insufficient.
    #[error("Bybit option {symbol} has a settlement asset different from its quote asset")]
    QuoteSettlementMismatch {
        /// Exact provider symbol.
        symbol: String,
    },
    /// The provider option type is not recognized.
    #[error("Bybit option {symbol} has unsupported option type {provider_value}")]
    UnknownOptionType {
        /// Exact provider symbol.
        symbol: String,
        /// Original provider option type.
        provider_value: String,
    },
    /// A recognized strike value is not available from the provider symbol.
    #[error("Bybit option {0} has no normalized strike price")]
    MissingStrike(String),
    /// The complete canonical option has not been registered.
    #[error("canonical Bybit option {0} is not registered")]
    CanonicalOptionNotRegistered(String),
    /// The provider supplies a minimum notional without an explicit denomination.
    #[error("Bybit option {0} has a minimum notional with no explicit asset denomination")]
    UndenominatedMinimumNotional(String),
    /// The exchange asset reference could not be represented.
    #[error("invalid Bybit exchange asset reference: {0}")]
    InvalidAssetReference(#[from] candela_domain::instrument::IdentifierError),
    /// The option strike failed domain validation.
    #[error("invalid canonical option strike: {0}")]
    InvalidStrike(#[from] StrikePriceError),
    /// The canonical contract size could not be constructed.
    #[error("invalid canonical option contract size: {0}")]
    InvalidContractSize(#[from] candela_domain::instrument::CanonicalContractSizeError),
    /// The fixed base-unit contract size could not be represented exactly.
    #[error("invalid canonical option base quantity: {0}")]
    InvalidVolume(#[from] VolumeError),
    /// The normalized trading-rules snapshot failed domain validation.
    #[error("invalid Bybit option trading rules: {0}")]
    TradingRules(#[from] TradingRulesError),
}

/// Converts one normalized Bybit option into a canonical discovery record.
///
/// The catalog must already contain explicit Bybit asset-reference bindings and
/// the complete canonical option identity. This function never creates asset or
/// instrument IDs and never falls back to ticker matching.
pub fn to_discovered_instrument(
    option: &BybitOptionInstrument,
    catalog: &MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveredInstrument, BybitOptionDiscoveryError> {
    let symbol = option.symbol().as_str().to_owned();
    let base_asset = resolve_asset(catalog, option.base_asset())?;
    let quote_asset = resolve_asset(catalog, option.quote_asset())?;
    let settlement_code = option.settlement_asset().ok_or_else(|| {
        BybitOptionDiscoveryError::MissingSettlementAsset {
            symbol: symbol.clone(),
        }
    })?;
    let settlement_asset = resolve_asset(catalog, settlement_code)?;

    if quote_asset.id() != settlement_asset.id() {
        return Err(BybitOptionDiscoveryError::QuoteSettlementMismatch { symbol });
    }

    let option_type = match option.option_type() {
        BybitOptionType::Call => DerivativeOptionType::Call,
        BybitOptionType::Put => DerivativeOptionType::Put,
        BybitOptionType::Unknown => {
            return Err(BybitOptionDiscoveryError::UnknownOptionType {
                symbol,
                provider_value: option.provider_options_type().to_owned(),
            });
        }
    };
    let strike = option
        .strike_price()
        .ok_or_else(|| BybitOptionDiscoveryError::MissingStrike(symbol.clone()))?;
    let strike = StrikePrice::new(strike)?;
    let option_terms = OptionContractTerms::new(
        option.expiry(),
        strike,
        option_type,
        OptionExerciseStyle::European,
        OptionSettlementStyle::CashSettled,
    );

    let contract_size =
        CanonicalContractSize::new(Volume::from_scaled(1, 0)?, base_asset.id().clone())?;
    let derivative_terms = CanonicalDerivativeTerms::new(
        ContractKind::Option {
            terms: option_terms,
        },
        MarginModel::Linear,
        settlement_asset.id().clone(),
        settlement_asset.id().clone(),
        contract_size,
    );
    let instrument_id = catalog
        .derivative_instrument_id(base_asset.id(), quote_asset.id(), &derivative_terms)
        .ok_or_else(|| BybitOptionDiscoveryError::CanonicalOptionNotRegistered(symbol.clone()))?;
    let canonical_instrument = catalog
        .instrument(instrument_id)
        .cloned()
        .ok_or_else(|| BybitOptionDiscoveryError::CanonicalOptionNotRegistered(symbol.clone()))?;

    let listing_product = DerivativeMarket::new(
        ContractKind::Option {
            terms: option_terms,
        },
        MarginModel::Linear,
        settlement_asset.code().clone(),
        settlement_asset.code().clone(),
    );
    let listing = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Bybit,
        option.symbol().clone(),
        candela_domain::market::MarketProduct::Derivative(listing_product),
    );
    let trading_rules = build_trading_rules(option, &listing, revision, observed_at)?;

    let mut assets = vec![base_asset.clone()];
    if quote_asset.id() != base_asset.id() {
        assets.push(quote_asset.clone());
    }
    if settlement_asset.id() != base_asset.id() && settlement_asset.id() != quote_asset.id() {
        assets.push(settlement_asset);
    }

    let listing_status = ListingStatusSnapshot::new(listing.clone(), observed_at, option.status());

    Ok(
        DiscoveredInstrument::new(assets, canonical_instrument, listing, trading_rules)
            .with_listing_status(listing_status),
    )
}

fn resolve_asset(
    catalog: &MarketCatalog,
    code: &AssetCode,
) -> Result<Asset, BybitOptionDiscoveryError> {
    let reference = ExchangeAssetReference::new(Exchange::Bybit, code.as_str())?;
    let asset_id = catalog
        .asset_id_for_reference(&reference)
        .ok_or_else(|| BybitOptionDiscoveryError::UnboundAsset(reference.clone()))?;
    catalog
        .asset(asset_id)
        .cloned()
        .ok_or_else(|| BybitOptionDiscoveryError::MissingAssetMetadata(asset_id.clone()))
}

fn build_trading_rules(
    option: &BybitOptionInstrument,
    listing: &InstrumentListing,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<Option<InstrumentTradingRules>, BybitOptionDiscoveryError> {
    let (Some(price_filter), Some(lot_size_filter)) =
        (option.price_filter(), option.lot_size_filter())
    else {
        return Ok(None);
    };
    if lot_size_filter.minimum_notional.is_some() {
        return Err(BybitOptionDiscoveryError::UndenominatedMinimumNotional(
            option.symbol().as_str().to_owned(),
        ));
    }

    Ok(Some(InstrumentTradingRules::new(
        listing.clone(),
        revision,
        observed_at,
        price_filter.tick_size,
        lot_size_filter.quantity_step,
        option.order_quantity_unit().clone(),
        Some(lot_size_filter.minimum_quantity),
        None,
        option.status(),
    )?))
}
