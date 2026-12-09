use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, ExchangeAssetReference, InstrumentId, InstrumentKind,
        MarketCatalog,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::{MarketTimestamp, Notional, Price},
};
use candela_ingestion::{
    MarketDiscoveryBatch,
    providers::lbank::{
        spot::LbankSpotInstruments,
        spot_discovery::{LbankSpotDiscoveryError, to_discovered_instrument},
    },
};

const SYMBOLS: &str = include_str!("fixtures/lbank_v3_spot_symbols.json");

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

fn first_spot(json: &str) -> candela_ingestion::providers::lbank::spot::LbankSpotInstrument {
    LbankSpotInstruments::parse(json).unwrap().instruments()[0].clone()
}

#[test]
fn maps_lbank_spot_pair_without_inventing_price_or_notional_rules() {
    let spot = first_spot(SYMBOLS);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, observed_at()).unwrap();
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
    assert_eq!(listing.exchange(), Exchange::Lbank);
    assert_eq!(listing.symbol().as_str(), "btc_usdt");
    assert_eq!(listing.product(), &MarketProduct::Spot);
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), spot.status());
    assert_eq!(status.observed_at(), observed_at());
    assert!(catalog.current_trading_rules(listing).is_none());

    assert_eq!(spot.quantity_increment().value().to_string(), "0.00001");
    assert_eq!(spot.minimum_quantity().value().to_string(), "0.00001");
    assert_eq!(spot.price_precision(), Price::from_str("0.01").unwrap());
    assert_eq!(
        spot.minimum_order_amount(),
        Notional::from_str("5").unwrap()
    );
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_spot_pair() {
    let spot = first_spot(SYMBOLS);
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(true, false), observed_at()),
        Err(LbankSpotDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&spot, &catalog(false, true), observed_at()),
        Err(LbankSpotDiscoveryError::CanonicalSpotNotRegistered { .. })
    ));
}

#[test]
fn preserves_offline_status_and_provider_precision_without_generic_rules() {
    let response = LbankSpotInstruments::parse(SYMBOLS).unwrap();
    let offline = &response.instruments()[1];
    assert_eq!(offline.provider_status(), "offline");
    assert_eq!(offline.provider_state(), 0);
    assert_eq!(
        offline.status(),
        candela_domain::instrument::TradingStatus::Suspended
    );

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
    let discovered = to_discovered_instrument(offline, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:eth-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(catalog.current_trading_rules(listing).is_none());
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), offline.status());
    assert_eq!(status.observed_at(), observed_at());
    assert_eq!(offline.quantity_increment().value().to_string(), "0.001");
}

#[test]
fn does_not_treat_minimum_order_amount_as_quote_denominated_notional() {
    let spot = first_spot(SYMBOLS);
    assert_eq!(
        spot.minimum_order_amount(),
        Notional::from_str("5").unwrap()
    );
    assert_eq!(spot.quote_asset().as_str(), "USDT");
    // The API schema does not state whether minOrderAmount is in base or quote units.
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&spot, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-spot").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(catalog.current_trading_rules(listing).is_none());
}
