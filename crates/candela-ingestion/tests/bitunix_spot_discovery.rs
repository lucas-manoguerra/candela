use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, ExchangeAssetReference, InstrumentId, InstrumentKind,
        MarketCatalog,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::MarketTimestamp,
};
use candela_ingestion::{
    MarketDiscoveryBatch,
    providers::bitunix::{
        spot::BitunixSpotPairs,
        spot_discovery::{BitunixSpotDiscoveryError, to_discovered_instrument},
    },
};

const PAIRS: &str = include_str!("fixtures/bitunix_spot_coin_pairs.json");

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
    let eth = asset("asset:ethereum", "ETH", "Ether");
    let usdt = asset("asset:tether", "USDT", "Tether");
    for value in [&btc, &eth, &usdt] {
        catalog.register_asset(value.clone()).unwrap();
    }
    for (code, id) in [("BTC", btc.id()), ("ETH", eth.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bitunix, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bitunix, "USDT").unwrap(),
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

fn observed_at() -> MarketTimestamp {
    "2026-12-09T19:00:00Z".parse().unwrap()
}

fn first_pair(json: &str) -> candela_ingestion::providers::bitunix::spot::BitunixSpotPair {
    BitunixSpotPairs::parse(json).unwrap().pairs()[0].clone()
}

#[test]
fn maps_bitunix_spot_pair_to_existing_canonical_pair_without_fabricating_rules() {
    let pair = first_pair(PAIRS);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&pair, &catalog, observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.assets_registered, 0);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);

    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(listing.exchange(), Exchange::Bitunix);
    assert_eq!(listing.symbol().as_str(), "BTCUSDT");
    assert_eq!(listing.product(), &MarketProduct::Spot);
    assert!(catalog.current_trading_rules(listing).is_none());
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(
        status.status(),
        candela_domain::instrument::TradingStatus::Trading
    );
    assert_eq!(status.observed_at(), observed_at());
    assert_eq!(pair.id(), Some("1"));
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_spot_pair() {
    let pair = first_pair(PAIRS);
    assert!(matches!(
        to_discovered_instrument(&pair, &catalog(true, false), observed_at()),
        Err(BitunixSpotDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&pair, &catalog(false, true), observed_at()),
        Err(BitunixSpotDiscoveryError::CanonicalSpotNotRegistered { .. })
    ));
}

#[test]
fn preserves_unknown_open_state_and_precision_metadata_without_generic_rules() {
    let unknown = PAIRS.replace("\"isOpen\": \"1\"", "\"isOpen\": 7");
    let pair = first_pair(&unknown);
    assert_eq!(pair.provider_is_open(), Some(7));
    assert_eq!(
        pair.status(),
        candela_domain::instrument::TradingStatus::Unknown
    );
    assert_eq!(pair.base_precision(), Some(8));
    assert_eq!(pair.quote_precision(), Some(2));
    assert_eq!(pair.minimum_price_raw(), Some("0.01"));
    assert_eq!(pair.precisions(), &["0.01".to_owned(), "0.001".to_owned()]);

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&pair, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(catalog.current_trading_rules(listing).is_none());
    assert_eq!(
        catalog.current_listing_status(listing).unwrap().status(),
        candela_domain::instrument::TradingStatus::Unknown
    );
}

#[test]
fn publishes_suspended_spot_status_without_generic_trading_rules() {
    let suspended = PAIRS.replace("\"isOpen\": \"1\"", "\"isOpen\": 0");
    let pair = first_pair(&suspended);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&pair, &catalog, observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog.current_listing_status(listing).unwrap().status(),
        candela_domain::instrument::TradingStatus::Suspended
    );
    assert!(catalog.current_trading_rules(listing).is_none());
}
