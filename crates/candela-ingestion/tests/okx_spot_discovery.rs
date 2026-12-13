use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, ExchangeAssetReference, InstrumentId, InstrumentKind,
        MarketCatalog, OrderQuantityUnit, RulesRevision, TradingStatus,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::MarketTimestamp,
};
use candela_ingestion::{
    MarketDiscoveryBatch, OkxSpotInstruments,
    providers::okx::spot_discovery::{OkxSpotDiscoveryError, to_discovered_instrument},
};

const RESPONSE: &str = include_str!("fixtures/okx_spot_instruments.json");

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn catalog(register_spot: bool, bind_quote: bool) -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let usdt = asset("asset:tether", "USDT", "Tether");
    let eth = asset("asset:ethereum", "ETH", "Ether");
    for value in [&btc, &usdt, &eth] {
        catalog.register_asset(value.clone()).unwrap();
    }
    for (code, id) in [("BTC", btc.id()), ("ETH", eth.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Okx, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Okx, "USDT").unwrap(),
                usdt.id().clone(),
            )
            .unwrap();
    }
    if register_spot {
        catalog
            .register_instrument(CanonicalInstrument::new(
                InstrumentId::new("instrument:btc-usdt-spot").unwrap(),
                InstrumentKind::Spot,
                btc.id().clone(),
                usdt.id().clone(),
            ))
            .unwrap();
    }
    catalog
}

fn first_spot(json: &str) -> candela_ingestion::providers::okx::spot::OkxSpotInstrument {
    OkxSpotInstruments::parse(json).unwrap().instruments()[0].clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_okx_spot_to_existing_canonical_pair_and_applies_exact_rules() {
    let mut catalog = catalog(true, true);
    let spot = first_spot(RESPONSE);
    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.assets_registered, 0);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 1);
    assert_eq!(outcome.listing_status_registered, 1);

    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), spot.status());
    assert_eq!(status.observed_at(), observed_at());
    assert_eq!(listing.exchange(), Exchange::Okx);
    assert_eq!(listing.symbol().as_str(), "BTC-USDT");
    assert_eq!(listing.product(), &MarketProduct::Spot);

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.1");
    assert_eq!(rules.quantity_increment().value().to_string(), "0.00000001");
    assert_eq!(
        rules.minimum_quantity().unwrap().value().to_string(),
        "0.00001"
    );
    assert_eq!(rules.quantity_unit(), &OrderQuantityUnit::BaseAsset);
    assert_eq!(rules.status(), TradingStatus::Trading);
    assert_eq!(rules.minimum_notional(), None);
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_spot_pair() {
    let spot = first_spot(RESPONSE);
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(true, false), revision(), observed_at()),
        Err(OkxSpotDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(false, true), revision(), observed_at()),
        Err(OkxSpotDiscoveryError::CanonicalSpotNotRegistered { .. })
    ));
}

#[test]
fn preserves_pre_market_state_and_rule_type_in_normalized_provider_data() {
    let response = OkxSpotInstruments::parse(RESPONSE).unwrap();
    let spot = &response.instruments()[1];
    assert_eq!(spot.provider_state(), "preopen");
    assert_eq!(spot.rule_type(), "pre_market");
    assert_eq!(spot.status(), TradingStatus::PreLaunch);

    let mut catalog = catalog(false, true);
    let eth = asset("asset:ethereum", "ETH", "Ether");
    let usdt = asset("asset:tether", "USDT", "Tether");
    catalog
        .register_instrument(CanonicalInstrument::new(
            InstrumentId::new("instrument:eth-usdt-spot").unwrap(),
            InstrumentKind::Spot,
            eth.id().clone(),
            usdt.id().clone(),
        ))
        .unwrap();
    let discovered = to_discovered_instrument(spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:eth-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog.current_trading_rules(listing).unwrap().status(),
        TradingStatus::PreLaunch
    );
}

#[test]
fn keeps_provider_maximum_order_limits_out_of_generic_rules() {
    let spot = first_spot(RESPONSE);
    assert_eq!(
        spot.maximum_limit_quantity().unwrap().to_string(),
        "9999999999"
    );
    assert_eq!(
        spot.maximum_market_size_usdt().unwrap().to_string(),
        "1000000"
    );
    assert_eq!(
        spot.maximum_limit_amount_usd().unwrap().to_string(),
        "1000000"
    );

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.minimum_notional(), None);
}

#[test]
fn unknown_provider_state_is_preserved_and_never_assumed_tradable() {
    let json = RESPONSE.replace("\"state\": \"live\"", "\"state\": \"future_state\"");
    let spot = first_spot(&json);
    assert_eq!(spot.provider_state(), "future_state");
    assert_eq!(spot.status(), TradingStatus::Unknown);

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog.current_trading_rules(listing).unwrap().status(),
        TradingStatus::Unknown
    );
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), TradingStatus::Unknown);
    assert_eq!(status.observed_at(), observed_at());
}
