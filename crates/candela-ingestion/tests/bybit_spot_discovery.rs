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
    providers::bybit::{
        spot::BybitSpotInstruments,
        spot_discovery::{BybitSpotDiscoveryError, to_discovered_instrument},
    },
};

const RESPONSE: &str = include_str!("fixtures/bybit_spot_instruments.json");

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
            ExchangeAssetReference::new(Exchange::Bybit, "BTC").unwrap(),
            btc.id().clone(),
        )
        .unwrap();
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bybit, "USDT").unwrap(),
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

fn first_spot() -> candela_ingestion::providers::bybit::spot::BybitSpotInstrument {
    BybitSpotInstruments::parse(RESPONSE).unwrap().instruments()[0].clone()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T19:00:00Z".parse().unwrap()
}

#[test]
fn maps_bybit_symbol_to_existing_canonical_spot_and_applies_atomically() {
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&first_spot(), &catalog, observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.assets_registered, 0);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);
    assert_eq!(catalog.listing_count(), 1);
    assert_eq!(catalog.trading_rules_listing_count(), 0);
    assert_eq!(catalog.listing_status_listing_count(), 1);

    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(
        status.status(),
        candela_domain::instrument::TradingStatus::Trading
    );
    assert_eq!(status.observed_at(), observed_at());
    assert_eq!(listing.exchange(), Exchange::Bybit);
    assert_eq!(listing.symbol().as_str(), "BTCUSDT");
    assert_eq!(listing.product(), &MarketProduct::Spot);
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_spot_pair() {
    let spot = first_spot();
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(true, false), observed_at()),
        Err(BybitSpotDiscoveryError::UnboundAsset(reference)) if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(false, true), observed_at()),
        Err(BybitSpotDiscoveryError::CanonicalSpotNotRegistered { .. })
    ));
}

#[test]
fn publishes_normalized_bybit_spot_statuses_independently_from_trading_rules() {
    let cases = [
        (
            "Trading",
            candela_domain::instrument::TradingStatus::Trading,
        ),
        (
            "PreLaunch",
            candela_domain::instrument::TradingStatus::PreLaunch,
        ),
        (
            "Settling",
            candela_domain::instrument::TradingStatus::Suspended,
        ),
        (
            "Delivering",
            candela_domain::instrument::TradingStatus::Suspended,
        ),
        (
            "Closed",
            candela_domain::instrument::TradingStatus::Delisted,
        ),
        (
            "FutureStatus",
            candela_domain::instrument::TradingStatus::Unknown,
        ),
    ];

    for (raw_status, expected_status) in cases {
        let response = RESPONSE.replacen(
            "\"status\": \"Trading\"",
            &format!("\"status\": \"{raw_status}\""),
            1,
        );
        let spot = BybitSpotInstruments::parse(&response)
            .unwrap()
            .instruments()[0]
            .clone();
        let mut catalog = catalog(true, true);
        let discovered = to_discovered_instrument(&spot, &catalog, observed_at()).unwrap();
        let outcome = MarketDiscoveryBatch::new(vec![discovered])
            .apply(&mut catalog)
            .unwrap();

        assert_eq!(outcome.listing_status_registered, 1, "{raw_status}");
        assert_eq!(outcome.trading_rules_registered, 0, "{raw_status}");

        let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
        let listing = catalog.listings_for(&id).next().unwrap();
        let snapshot = catalog.current_listing_status(listing).unwrap();
        assert_eq!(snapshot.status(), expected_status, "{raw_status}");
        assert_eq!(snapshot.observed_at(), observed_at(), "{raw_status}");
        assert!(catalog.current_trading_rules(listing).is_none());
    }
}

#[test]
fn preserves_exchange_native_symbol_without_interpreting_xstock_multiplier() {
    let mut catalog = catalog(false, true);
    let nvda = asset("asset:nvidia-token", "NVDA", "NVIDIA Token");
    catalog.register_asset(nvda.clone()).unwrap();
    catalog
        .bind_asset_reference(
            ExchangeAssetReference::new(Exchange::Bybit, "NVDA").unwrap(),
            nvda.id().clone(),
        )
        .unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            InstrumentId::new("instrument:nvda-usdt-spot").unwrap(),
            InstrumentKind::Spot,
            nvda.id().clone(),
            AssetId::new("asset:tether").unwrap(),
        ))
        .unwrap();

    let xstock = BybitSpotInstruments::parse(RESPONSE).unwrap().instruments()[1].clone();
    let discovered = to_discovered_instrument(&xstock, &catalog, observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    assert_eq!(outcome.listings_processed, 1);
    let id = InstrumentId::new("instrument:nvda-usdt-spot").unwrap();
    assert_eq!(
        catalog.listings_for(&id).next().unwrap().symbol().as_str(),
        "NVDAUSDT"
    );
}
