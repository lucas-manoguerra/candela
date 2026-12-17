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

// Test fixtures are shared with the validated-page tests to keep provider
// metadata and canonical identity declarations consistent.
#[cfg(test)]
pub(crate) mod test_support {
    use candela_domain::{
        instrument::{
            Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, CanonicalInstrument,
            ExchangeAssetReference, InstrumentId, MarketCatalog,
        },
        market::{AssetCode, ContractKind, Exchange, MarginModel},
        market_data::{MarketTimestamp, Volume},
    };

    pub(crate) const DELIVERY_TIME_MILLIS: &str = "1800000000000";

    pub(crate) fn catalog(include_perpetual: bool, include_dated_future: bool) -> MarketCatalog {
        let mut catalog = MarketCatalog::new();
        for (id, code, name) in [
            ("asset:bitcoin", "BTC", "Bitcoin"),
            ("asset:usd", "USD", "US Dollar"),
            ("asset:ethereum", "ETH", "Ethereum"),
        ] {
            catalog
                .register_asset(
                    Asset::new(
                        AssetId::new(id).unwrap(),
                        AssetCode::new(code).unwrap(),
                        name,
                    )
                    .unwrap(),
                )
                .unwrap();
            catalog
                .bind_asset_reference(
                    ExchangeAssetReference::new(Exchange::Bybit, code).unwrap(),
                    AssetId::new(id).unwrap(),
                )
                .unwrap();
        }

        let bitcoin = AssetId::new("asset:bitcoin").unwrap();
        let usd = AssetId::new("asset:usd").unwrap();

        if include_perpetual {
            let terms = CanonicalDerivativeTerms::new(
                ContractKind::Perpetual,
                MarginModel::Inverse,
                bitcoin.clone(),
                bitcoin.clone(),
                CanonicalContractSize::new("1".parse::<Volume>().unwrap(), usd.clone()).unwrap(),
            );
            catalog
                .register_instrument(CanonicalInstrument::new_derivative(
                    InstrumentId::new("instrument:btc-usd-1usd-inverse-perpetual").unwrap(),
                    bitcoin.clone(),
                    usd.clone(),
                    terms,
                ))
                .unwrap();
        }

        if include_dated_future {
            let expiry = MarketTimestamp::from_unix_nanoseconds(
                DELIVERY_TIME_MILLIS.parse::<i128>().unwrap() * 1_000_000,
            )
            .unwrap();
            let terms = CanonicalDerivativeTerms::new(
                ContractKind::DatedFuture { expiry },
                MarginModel::Inverse,
                bitcoin.clone(),
                bitcoin,
                CanonicalContractSize::new("1".parse::<Volume>().unwrap(), usd.clone()).unwrap(),
            );
            catalog
                .register_instrument(CanonicalInstrument::new_derivative(
                    InstrumentId::new("instrument:btc-usd-inverse-future").unwrap(),
                    AssetId::new("asset:bitcoin").unwrap(),
                    usd,
                    terms,
                ))
                .unwrap();
        }

        catalog
    }

    pub(crate) fn instrument(
        symbol: &str,
        base: &str,
        contract_type: &str,
        status: &str,
        settlement: &str,
        delivery_time: Option<&str>,
    ) -> String {
        let delivery = delivery_time
            .map(|value| format!(r#","deliveryTime":"{value}""#))
            .unwrap_or_default();
        format!(
            r#"{{"symbol":"{symbol}","baseCoin":"{base}","quoteCoin":"USD","settleCoin":"{settlement}","contractType":"{contract_type}","status":"{status}"{delivery},"priceFilter":{{"tickSize":"0.5"}},"lotSizeFilter":{{"minOrderQty":"1","qtyStep":"1"}}}}"#
        )
    }

    pub(crate) fn response(instruments: &[String], cursor: &str) -> String {
        format!(
            r#"{{"retCode":0,"retMsg":"OK","result":{{"category":"inverse","nextPageCursor":"{cursor}","list":[{}]}}}}"#,
            instruments.join(",")
        )
    }

    pub(crate) fn revision() -> candela_domain::instrument::RulesRevision {
        candela_domain::instrument::RulesRevision::new(1).unwrap()
    }

    pub(crate) fn observed_at() -> MarketTimestamp {
        "2026-12-16T00:00:00Z".parse().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candela_domain::{
        instrument::{InstrumentId, InstrumentKind},
        market::{ContractKind, MarginModel, MarketProduct},
    };

    use super::test_support::{catalog, instrument, observed_at, revision};

    #[test]
    fn maps_inverse_perpetual_with_underlying_margin_and_usd_contract_denomination() {
        let mut catalog = catalog(true, false);
        let parsed =
            super::super::inverse::BybitInverseInstruments::parse(&test_support::response(
                &[instrument(
                    "BTCUSD",
                    "BTC",
                    "InversePerpetual",
                    "Trading",
                    "BTC",
                    None,
                )],
                "",
            ))
            .unwrap();
        let discovered = to_discovered_instrument(
            &parsed.instruments()[0],
            &catalog,
            revision(),
            observed_at(),
        )
        .unwrap();

        let outcome = crate::MarketDiscoveryBatch::new(vec![discovered])
            .apply(&mut catalog)
            .unwrap();

        assert_eq!(outcome.records_processed, 1);
        assert_eq!(outcome.listings_processed, 1);
        assert_eq!(outcome.listing_status_registered, 1);
        assert_eq!(outcome.trading_rules_registered, 1);
        assert_eq!(catalog.listing_count(), 1);
        assert_eq!(catalog.trading_rules_snapshot_count(), 1);

        let instrument_id = InstrumentId::new("instrument:btc-usd-1usd-inverse-perpetual").unwrap();
        let canonical = catalog.instrument(&instrument_id).unwrap();
        assert_eq!(canonical.kind(), InstrumentKind::Derivative);
        let terms = canonical.derivative_terms().unwrap();
        assert_eq!(terms.margin_model(), MarginModel::Inverse);
        assert_eq!(terms.margin_asset().as_str(), "asset:bitcoin");
        assert_eq!(terms.settlement_asset().as_str(), "asset:bitcoin");
        assert_eq!(terms.contract_size().amount().to_string(), "1");
        assert_eq!(terms.contract_size().asset().as_str(), "asset:usd");

        let listing = catalog.listings().next().unwrap();
        assert_eq!(listing.symbol().as_str(), "BTCUSD");
        assert!(matches!(
            listing.product(),
            MarketProduct::Derivative(market)
                if market.margin_model() == MarginModel::Inverse
        ));
    }

    #[test]
    fn maps_inverse_dated_future_using_exact_delivery_time_identity() {
        let mut catalog = catalog(false, true);
        let parsed =
            super::super::inverse::BybitInverseInstruments::parse(&test_support::response(
                &[instrument(
                    "BTCUSD",
                    "BTC",
                    "InverseFutures",
                    "Trading",
                    "BTC",
                    Some(test_support::DELIVERY_TIME_MILLIS),
                )],
                "",
            ))
            .unwrap();

        let discovered = to_discovered_instrument(
            &parsed.instruments()[0],
            &catalog,
            revision(),
            observed_at(),
        )
        .unwrap();
        crate::MarketDiscoveryBatch::new(vec![discovered])
            .apply(&mut catalog)
            .unwrap();

        let instrument_id = InstrumentId::new("instrument:btc-usd-inverse-future").unwrap();
        let terms = catalog
            .instrument(&instrument_id)
            .unwrap()
            .derivative_terms()
            .unwrap();
        assert_eq!(terms.margin_model(), MarginModel::Inverse);
        assert_eq!(
            terms.contract_kind(),
            &ContractKind::DatedFuture {
                expiry: test_support::DELIVERY_TIME_MILLIS
                    .parse::<i128>()
                    .map(|millis| millis * 1_000_000)
                    .map(|nanos| {
                        candela_domain::market_data::MarketTimestamp::from_unix_nanoseconds(nanos)
                            .unwrap()
                    })
                    .unwrap()
            }
        );
        assert_eq!(catalog.listing_count(), 1);
    }

    #[test]
    fn rejects_inverse_contract_whose_settlement_is_not_the_underlying_asset() {
        let catalog = catalog(true, false);
        let parsed =
            super::super::inverse::BybitInverseInstruments::parse(&test_support::response(
                &[instrument(
                    "BTCUSD",
                    "BTC",
                    "InversePerpetual",
                    "Trading",
                    "USD",
                    None,
                )],
                "",
            ))
            .unwrap();

        assert!(matches!(
            to_discovered_instrument(
                &parsed.instruments()[0],
                &catalog,
                revision(),
                observed_at(),
            ),
            Err(BybitInverseDiscoveryError::BaseSettlementMismatch { symbol })
                if symbol == "BTCUSD"
        ));
    }

    #[test]
    fn rejects_inverse_contract_without_a_registered_canonical_derivative_identity() {
        let catalog = catalog(false, false);
        let parsed =
            super::super::inverse::BybitInverseInstruments::parse(&test_support::response(
                &[instrument(
                    "BTCUSD",
                    "BTC",
                    "InversePerpetual",
                    "Trading",
                    "BTC",
                    None,
                )],
                "",
            ))
            .unwrap();

        assert!(matches!(
            to_discovered_instrument(
                &parsed.instruments()[0],
                &catalog,
                revision(),
                observed_at(),
            ),
            Err(BybitInverseDiscoveryError::CanonicalDerivativeNotRegistered { symbol })
                if symbol == "BTCUSD"
        ));
    }
}
