use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, CanonicalInstrument,
        ExchangeAssetReference, InstrumentId, MarketCatalog, OrderQuantityUnit, RulesRevision,
        TradingStatus,
    },
    market::{AssetCode, ContractKind, Exchange, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Volume},
};
use candela_ingestion::{
    MarketDiscoveryBatch,
    providers::bybit::{
        inverse::BybitInverseInstruments,
        inverse_discovery::{BybitInverseDiscoveryError, to_discovered_instrument},
    },
};

const RESPONSE: &str = include_str!("fixtures/bybit_inverse_instruments.json");

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn perpetual_catalog(register_contract: bool, bind_quote: bool) -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let usd = asset("asset:usd", "USD", "US Dollar");
    let eth = asset("asset:ethereum", "ETH", "Ether");
    for value in [&btc, &usd, &eth] {
        catalog.register_asset(value.clone()).unwrap();
    }

    for (code, id) in [("BTC", btc.id()), ("ETH", eth.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bybit, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bybit, "USD").unwrap(),
                usd.id().clone(),
            )
            .unwrap();
    }

    if register_contract {
        let size =
            CanonicalContractSize::new(Volume::from_str("1").unwrap(), usd.id().clone()).unwrap();
        let terms = CanonicalDerivativeTerms::new(
            ContractKind::Perpetual,
            MarginModel::Inverse,
            btc.id().clone(),
            btc.id().clone(),
            size,
        );
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                InstrumentId::new("instrument:btc-usd-1usd-inverse-perpetual").unwrap(),
                btc.id().clone(),
                usd.id().clone(),
                terms,
            ))
            .unwrap();
    }
    catalog
}

fn first_contract(
    json: &str,
) -> candela_ingestion::providers::bybit::inverse::BybitInverseInstrument {
    BybitInverseInstruments::parse(json).unwrap().instruments()[0].clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_inverse_perpetual_with_usd_contracts_and_underlying_settlement() {
    let mut catalog = perpetual_catalog(true, true);
    let contract = first_contract(RESPONSE);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 1);
    assert_eq!(outcome.listing_status_registered, 1);

    let id = InstrumentId::new("instrument:btc-usd-1usd-inverse-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), TradingStatus::Trading);
    assert_eq!(status.observed_at(), observed_at());
    assert_eq!(listing.exchange(), Exchange::Bybit);
    assert_eq!(listing.symbol().as_str(), "BTCUSD");
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Inverse
                && market.margin_asset().as_str() == "BTC"
                && market.settlement_asset().as_str() == "BTC"
                && market.contract_kind() == &ContractKind::Perpetual
    ));

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.5");
    assert_eq!(rules.quantity_increment().value().to_string(), "1");
    assert_eq!(rules.minimum_quantity().unwrap().value().to_string(), "1");
    let expected_unit = OrderQuantityUnit::Contracts(
        candela_domain::instrument::ContractSize::new(
            Volume::from_str("1").unwrap(),
            AssetCode::new("USD").unwrap(),
        )
        .unwrap(),
    );
    assert_eq!(rules.quantity_unit(), &expected_unit);
    assert_eq!(rules.status(), TradingStatus::Trading);
    assert_eq!(rules.minimum_notional(), None);
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let contract = first_contract(RESPONSE);
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &perpetual_catalog(true, false),
            revision(),
            observed_at()
        ),
        Err(BybitInverseDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USD"
    ));
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &perpetual_catalog(false, true),
            revision(),
            observed_at()
        ),
        Err(BybitInverseDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn rejects_missing_or_non_underlying_settlement_asset() {
    let mut missing: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    missing["result"]["list"][0]
        .as_object_mut()
        .unwrap()
        .remove("settleCoin");
    let missing_contract = first_contract(&serde_json::to_string(&missing).unwrap());
    assert!(matches!(
        to_discovered_instrument(
            &missing_contract,
            &perpetual_catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BybitInverseDiscoveryError::MissingSettlementAsset { .. })
    ));

    let mut mismatched: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    mismatched["result"]["list"][0]["settleCoin"] = serde_json::Value::String("ETH".to_owned());
    let mismatched_contract = first_contract(&serde_json::to_string(&mismatched).unwrap());
    assert!(matches!(
        to_discovered_instrument(
            &mismatched_contract,
            &perpetual_catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BybitInverseDiscoveryError::BaseSettlementMismatch { .. })
    ));
}

#[test]
fn rejects_unknown_contract_lifecycle_without_inventing_perpetual_semantics() {
    let json = RESPONSE.replace("InversePerpetual", "UnrecognizedContract");
    let contract = first_contract(&json);
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &perpetual_catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BybitInverseDiscoveryError::UnsupportedContractKind { .. })
    ));
}

#[test]
fn incomplete_filters_allow_listing_without_generic_rules_snapshot() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    value["result"]["list"][0]
        .as_object_mut()
        .unwrap()
        .remove("priceFilter");
    let json = serde_json::to_string(&value).unwrap();
    let contract = first_contract(&json);
    let mut catalog = perpetual_catalog(true, true);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usd-1usd-inverse-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), TradingStatus::Trading);
    assert_eq!(status.observed_at(), observed_at());
    assert!(catalog.current_trading_rules(listing).is_none());
}

#[test]
fn maps_inverse_dated_future_using_exact_delivery_instant() {
    let response = BybitInverseInstruments::parse(RESPONSE).unwrap();
    let contract = response.instruments()[1].clone();
    let expiry = contract.expiry().unwrap();
    let mut catalog = perpetual_catalog(false, true);
    let eth = asset("asset:ethereum", "ETH", "Ether");
    let usd = asset("asset:usd", "USD", "US Dollar");
    let size =
        CanonicalContractSize::new(Volume::from_str("1").unwrap(), usd.id().clone()).unwrap();
    let terms = CanonicalDerivativeTerms::new(
        ContractKind::DatedFuture { expiry },
        MarginModel::Inverse,
        eth.id().clone(),
        eth.id().clone(),
        size,
    );
    let id = InstrumentId::new("instrument:eth-usd-inverse-jan27").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            id.clone(),
            eth.id().clone(),
            usd.id().clone(),
            terms,
        ))
        .unwrap();

    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Inverse
                && market.contract_kind().expiry() == Some(expiry)
                && market.settlement_asset().as_str() == "ETH"
    ));
}
