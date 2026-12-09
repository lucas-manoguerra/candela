use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, CanonicalInstrument,
        ExchangeAssetReference, InstrumentId, MarketCatalog,
    },
    market::{AssetCode, ContractKind, Exchange, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Volume},
};
use candela_ingestion::{
    MarketDiscoveryBatch,
    providers::lbank::{
        linear::LbankLinearInstruments,
        linear_discovery::{LbankLinearDiscoveryError, to_discovered_instrument},
    },
};

const SYMBOLS: &str = include_str!("fixtures/lbank_v3_linear_symbols.json");

fn observed_at() -> MarketTimestamp {
    "2026-12-09T19:00:00Z".parse().unwrap()
}

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn catalog(register_btc: bool, bind_quote: bool) -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let eth = asset("asset:ethereum", "ETH", "Ether");
    let usdt = asset("asset:tether", "USDT", "Tether");
    for value in [&btc, &eth, &usdt] {
        catalog.register_asset(value.clone()).unwrap();
    }
    for (code, id) in [("BTC", btc.id()), ("ETH", eth.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Lbank, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Lbank, "USDT").unwrap(),
                usdt.id().clone(),
            )
            .unwrap();
    }
    if register_btc {
        let size =
            CanonicalContractSize::new(Volume::from_str("1").unwrap(), btc.id().clone()).unwrap();
        let terms = CanonicalDerivativeTerms::new(
            ContractKind::Perpetual,
            MarginModel::Linear,
            usdt.id().clone(),
            usdt.id().clone(),
            size,
        );
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap(),
                btc.id().clone(),
                usdt.id().clone(),
                terms,
            ))
            .unwrap();
    }
    catalog
}

fn first_linear(json: &str) -> candela_ingestion::providers::lbank::linear::LbankLinearInstrument {
    LbankLinearInstruments::parse(json).unwrap().instruments()[0].clone()
}

#[test]
fn maps_lbank_linear_perpetual_without_fabricating_price_ticks() {
    let linear = first_linear(SYMBOLS);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&linear, &catalog, observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);

    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(listing.exchange(), Exchange::Lbank);
    assert_eq!(listing.symbol().as_str(), "BTCUSDT");
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Linear
                && market.margin_asset().as_str() == "USDT"
                && market.settlement_asset().as_str() == "USDT"
                && market.contract_kind() == &ContractKind::Perpetual
    ));
    assert!(catalog.current_trading_rules(listing).is_none());
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), linear.status());
    assert_eq!(status.observed_at(), observed_at());

    assert_eq!(linear.quantity_increment().value().to_string(), "0.00001");
    assert_eq!(linear.minimum_quantity().value().to_string(), "0.00001");
    assert_eq!(linear.minimum_order_amount().to_string(), "5");
    assert_eq!(linear.price_precision().to_string(), "0.01");
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let linear = first_linear(SYMBOLS);
    assert!(matches!(
        to_discovered_instrument(&linear, &catalog(true, false), observed_at()),
        Err(LbankLinearDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&linear, &catalog(false, true), observed_at()),
        Err(LbankLinearDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn scheduled_status_transition_does_not_change_perpetual_identity() {
    let response = LbankLinearInstruments::parse(SYMBOLS).unwrap();
    let offline = &response.instruments()[1];
    assert_eq!(
        offline.status(),
        candela_domain::instrument::TradingStatus::Suspended
    );
    assert_eq!(offline.next_status_change_at_ms(), Some(1_796_827_200_000));

    let mut catalog = catalog(false, true);
    let eth = asset("asset:ethereum", "ETH", "Ether");
    let usdt = asset("asset:tether", "USDT", "Tether");
    let size =
        CanonicalContractSize::new(Volume::from_str("1").unwrap(), eth.id().clone()).unwrap();
    let terms = CanonicalDerivativeTerms::new(
        ContractKind::Perpetual,
        MarginModel::Linear,
        usdt.id().clone(),
        usdt.id().clone(),
        size,
    );
    let id = InstrumentId::new("instrument:eth-usdt-linear-perpetual").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            id.clone(),
            eth.id().clone(),
            usdt.id().clone(),
            terms,
        ))
        .unwrap();
    let discovered = to_discovered_instrument(offline, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market) if market.contract_kind() == &ContractKind::Perpetual
    ));
    assert!(catalog.current_trading_rules(listing).is_none());
    assert_eq!(
        catalog.current_listing_status(listing).unwrap().status(),
        offline.status(),
    );
}

#[test]
fn unknown_provider_status_remains_unknown_and_minimum_amount_is_not_denomination_guessed() {
    let unknown = SYMBOLS.replace("\"status\":\"online\"", "\"status\":\"future_state\"");
    let linear = first_linear(&unknown);
    assert_eq!(
        linear.status(),
        candela_domain::instrument::TradingStatus::Unknown
    );
    assert_eq!(linear.minimum_order_amount().to_string(), "5");

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&linear, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(catalog.current_trading_rules(listing).is_none());
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), linear.status());
    assert_eq!(status.observed_at(), observed_at());
}
