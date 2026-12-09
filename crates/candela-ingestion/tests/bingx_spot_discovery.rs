use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, ExchangeAssetReference, InstrumentId, InstrumentKind,
        MarketCatalog, MinimumNotional, OrderQuantityUnit, RulesRevision, TradingStatus,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::{MarketTimestamp, Notional},
};
use candela_ingestion::{
    MarketDiscoveryBatch,
    providers::bingx::{
        spot::BingxSpotSymbols,
        spot_discovery::{BingxSpotDiscoveryError, to_discovered_instrument},
    },
};

const RESPONSE: &str = include_str!("fixtures/bingx_spot_symbols.json");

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
    catalog.register_asset(btc.clone()).unwrap();
    catalog.register_asset(usdt.clone()).unwrap();
    catalog
        .bind_asset_reference(
            ExchangeAssetReference::new(Exchange::Bingx, "BTC").unwrap(),
            btc.id().clone(),
        )
        .unwrap();
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bingx, "USDT").unwrap(),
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

fn first_spot(json: &str) -> candela_ingestion::providers::bingx::spot::BingxSpotInstrument {
    BingxSpotSymbols::parse(json).unwrap().symbols()[0].clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_bingx_spot_to_existing_pair_with_base_quantity_and_quote_notional_rules() {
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
    assert_eq!(listing.exchange(), Exchange::Bingx);
    assert_eq!(listing.symbol().as_str(), "BTC-USDT");
    assert_eq!(listing.product(), &MarketProduct::Spot);
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), spot.status());
    assert_eq!(status.observed_at(), observed_at());

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.01");
    assert_eq!(rules.quantity_increment().value().to_string(), "0.000001");
    assert_eq!(
        rules.minimum_quantity().unwrap().value().to_string(),
        "0.0001826"
    );
    assert_eq!(rules.quantity_unit(), &OrderQuantityUnit::BaseAsset);
    assert_eq!(
        rules.minimum_notional(),
        Some(&MinimumNotional::new(
            Notional::from_str("0.5").unwrap(),
            AssetCode::new("USDT").unwrap(),
        ))
    );
    assert_eq!(rules.status(), TradingStatus::Trading);
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_spot_pair() {
    let spot = first_spot(RESPONSE);
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(true, false), revision(), observed_at()),
        Err(BingxSpotDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(false, true), revision(), observed_at()),
        Err(BingxSpotDiscoveryError::CanonicalSpotNotRegistered { .. })
    ));
}

#[test]
fn resolves_noncanonical_provider_ticker_only_through_explicit_reference_binding() {
    let json = r#"{"code":0,"data":{"symbols":[
        {"symbol":"$RIF-USDT","minQty":1,"maxQty":100,"minNotional":1,"maxNotional":1000,"status":1,"tickSize":0.00001,"stepSize":0.1}
    ]}}"#;
    let spot = first_spot(json);
    let mut catalog = MarketCatalog::new();
    let rif = asset("asset:rif", "RIF", "RIF");
    let usdt = asset("asset:tether", "USDT", "Tether");
    catalog.register_asset(rif.clone()).unwrap();
    catalog.register_asset(usdt.clone()).unwrap();
    catalog
        .bind_asset_reference(
            ExchangeAssetReference::new(Exchange::Bingx, "$RIF").unwrap(),
            rif.id().clone(),
        )
        .unwrap();
    catalog
        .bind_asset_reference(
            ExchangeAssetReference::new(Exchange::Bingx, "USDT").unwrap(),
            usdt.id().clone(),
        )
        .unwrap();
    let id = InstrumentId::new("instrument:rif-usdt-spot").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            id.clone(),
            InstrumentKind::Spot,
            rif.id().clone(),
            usdt.id().clone(),
        ))
        .unwrap();

    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(listing.symbol().as_str(), "$RIF-USDT");
}

#[test]
fn keeps_provider_side_permissions_and_maximum_limits_outside_generic_rules() {
    let response = BingxSpotSymbols::parse(RESPONSE).unwrap();
    let spot = &response.symbols()[0];
    assert_eq!(spot.api_state_buy(), Some(true));
    assert_eq!(spot.api_state_sell(), Some(true));
    assert_eq!(spot.maximum_quantity().to_string(), "18.2663756");
    assert_eq!(
        spot.maximum_notional(),
        Some(Notional::from_str("7588825.16352942").unwrap())
    );

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.minimum_notional().unwrap().asset().as_str(), "USDT");
    assert_eq!(rules.status(), TradingStatus::Trading);
}

#[test]
fn unknown_provider_status_is_preserved_as_unknown_in_generic_rules() {
    let response = BingxSpotSymbols::parse(RESPONSE).unwrap();
    let spot = &response.symbols()[1];
    assert_eq!(spot.provider_status(), 10);
    assert_eq!(spot.status(), TradingStatus::Unknown);
    assert_eq!(spot.api_state_buy(), Some(true));
    assert_eq!(spot.api_state_sell(), Some(false));

    let mut catalog = MarketCatalog::new();
    let sample = asset("asset:sample", "SAMPLE", "Sample");
    let usdc = asset("asset:usdc", "USDC", "USD Coin");
    catalog.register_asset(sample.clone()).unwrap();
    catalog.register_asset(usdc.clone()).unwrap();
    for (code, id) in [("SAMPLE", sample.id()), ("USDC", usdc.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bingx, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    let id = InstrumentId::new("instrument:sample-usdc-spot").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            id.clone(),
            InstrumentKind::Spot,
            sample.id().clone(),
            usdc.id().clone(),
        ))
        .unwrap();

    let discovered = to_discovered_instrument(spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog.current_trading_rules(listing).unwrap().status(),
        TradingStatus::Unknown
    );
}
