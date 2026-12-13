use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, ExchangeAssetReference, InstrumentId, InstrumentKind,
        MarketCatalog, OrderQuantityUnit, RulesRevision, TradingStatus,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::MarketTimestamp,
};
use candela_ingestion::{
    BinanceSpotExchangeInfo, MarketDiscoveryBatch,
    providers::binance::spot_discovery::{BinanceSpotDiscoveryError, to_discovered_instrument},
};

const RESPONSE: &str = include_str!("fixtures/binance_spot_exchange_info.json");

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
            ExchangeAssetReference::new(Exchange::Binance, "BTC").unwrap(),
            btc.id().clone(),
        )
        .unwrap();
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Binance, "USDT").unwrap(),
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

fn first_spot(json: &str) -> candela_ingestion::providers::binance::spot::BinanceSpotInstrument {
    BinanceSpotExchangeInfo::parse(json).unwrap().symbols()[0].clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_binance_spot_to_existing_canonical_pair_and_applies_rules_atomically() {
    let mut catalog = catalog(true, true);
    let discovered =
        to_discovered_instrument(&first_spot(RESPONSE), &catalog, revision(), observed_at())
            .unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.assets_registered, 0);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 1);

    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(listing.exchange(), Exchange::Binance);
    assert_eq!(listing.symbol().as_str(), "BTCUSDT");
    assert_eq!(listing.product(), &MarketProduct::Spot);

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.01000000");
    assert_eq!(rules.quantity_increment().value().to_string(), "0.00001000");
    assert_eq!(
        rules.minimum_quantity().unwrap().value().to_string(),
        "0.00001000"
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
        Err(BinanceSpotDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(false, true), revision(), observed_at()),
        Err(BinanceSpotDiscoveryError::CanonicalSpotNotRegistered { .. })
    ));
}

#[test]
fn incomplete_price_or_standard_lot_filters_allow_listing_without_rules() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    let filters = value["symbols"][0]["filters"].as_array_mut().unwrap();
    filters.retain(|filter| {
        filter["filterType"] != "PRICE_FILTER" && filter["filterType"] != "LOT_SIZE"
    });
    let json = serde_json::to_string(&value).unwrap();
    let spot = first_spot(&json);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), spot.status());
    assert_eq!(status.observed_at(), observed_at());
    assert!(catalog.current_trading_rules(listing).is_none());
}

#[test]
fn preserves_binance_notional_filter_semantics_outside_generic_rules() {
    let spot = first_spot(RESPONSE);
    assert_eq!(spot.notional_filters().len(), 1);
    assert_eq!(spot.notional_asset().as_str(), "USDT");
    assert!(spot.notional_filters()[0].minimum_applies_to_market);

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog
            .current_trading_rules(listing)
            .unwrap()
            .minimum_notional(),
        None
    );
}

#[test]
fn carries_conservative_provider_status_into_the_rules_snapshot() {
    let json = RESPONSE.replace("\"status\": \"TRADING\"", "\"status\": \"BREAK\"");
    let spot = first_spot(&json);
    assert_eq!(spot.status(), TradingStatus::Suspended);

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog.current_trading_rules(listing).unwrap().status(),
        TradingStatus::Suspended
    );
}

#[test]
fn does_not_use_market_lot_size_as_standard_quantity_rules() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    let filters = value["symbols"][0]["filters"].as_array_mut().unwrap();
    filters.retain(|filter| filter["filterType"] != "LOT_SIZE");
    let market_lot = filters
        .iter_mut()
        .find(|filter| filter["filterType"] == "MARKET_LOT_SIZE")
        .unwrap();
    market_lot["minQty"] = serde_json::Value::String("0.001".to_owned());
    market_lot["maxQty"] = serde_json::Value::String("100".to_owned());
    market_lot["stepSize"] = serde_json::Value::String("0.001".to_owned());

    let json = serde_json::to_string(&value).unwrap();
    let spot = first_spot(&json);
    assert!(spot.price_increment().is_some());
    assert_eq!(spot.quantity_increment(), None);
    assert!(spot.market_lot_size().unwrap().step_size.is_some());

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
}
