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
    providers::bitunix::{
        futures::BitunixFuturesPairs,
        futures_discovery::{BitunixFuturesDiscoveryError, to_discovered_instrument},
    },
};

const PAIRS: &str = include_str!("fixtures/bitunix_futures_trading_pairs.json");

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn catalog(register_perpetual: bool, bind_quote: bool) -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let eth = asset("asset:ethereum", "ETH", "Ether");
    let usdt = asset("asset:tether", "USDT", "Tether");
    let usdc = asset("asset:usd-coin", "USDC", "USD Coin");
    for value in [&btc, &eth, &usdt, &usdc] {
        catalog.register_asset(value.clone()).unwrap();
    }
    for (code, id) in [("BTC", btc.id()), ("ETH", eth.id()), ("USDC", usdc.id())] {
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
    if register_perpetual {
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

fn observed_at() -> MarketTimestamp {
    "2026-12-09T19:00:00Z".parse().unwrap()
}

fn first_pair(json: &str) -> candela_ingestion::providers::bitunix::futures::BitunixFuturesPair {
    BitunixFuturesPairs::parse(json).unwrap().pairs()[0].clone()
}

#[test]
fn maps_bitunix_usdt_perpetual_without_inventing_precision_based_rules() {
    let pair = first_pair(PAIRS);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&pair, &catalog, observed_at()).unwrap();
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
    assert_eq!(listing.exchange(), Exchange::Bitunix);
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
    assert_eq!(
        status.status(),
        candela_domain::instrument::TradingStatus::Trading
    );
    assert_eq!(status.observed_at(), observed_at());

    assert_eq!(pair.minimum_trade_volume().unwrap().to_string(), "0.0001");
    assert_eq!(
        pair.maximum_limit_order_volume().unwrap().to_string(),
        "100000"
    );
    assert_eq!(
        pair.maximum_market_order_volume().unwrap().to_string(),
        "50000"
    );
    assert_eq!(pair.base_precision(), Some(4));
    assert_eq!(pair.quote_precision(), Some(1));
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let pair = first_pair(PAIRS);
    assert!(matches!(
        to_discovered_instrument(&pair, &catalog(true, false), observed_at()),
        Err(BitunixFuturesDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&pair, &catalog(false, true), observed_at()),
        Err(BitunixFuturesDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn validates_provider_symbol_and_usdt_settlement_currency() {
    let mismatch = PAIRS.replacen("\"symbol\": \"BTCUSDT\"", "\"symbol\": \"FOOUSDT\"", 1);
    let pair = first_pair(&mismatch);
    assert!(matches!(
        to_discovered_instrument(&pair, &catalog(true, true), observed_at()),
        Err(BitunixFuturesDiscoveryError::SymbolMismatch { .. })
    ));

    let usdc = PAIRS
        .replace("\"symbol\": \"BTCUSDT\"", "\"symbol\": \"BTCUSDC\"")
        .replace("\"quote\": \"USDT\"", "\"quote\": \"USDC\"");
    let pair = first_pair(&usdc);
    assert!(matches!(
        to_discovered_instrument(&pair, &catalog(true, true), observed_at()),
        Err(BitunixFuturesDiscoveryError::UnsupportedQuoteAsset { .. })
    ));
}

#[test]
fn scheduled_delisting_does_not_become_a_dated_contract_expiry() {
    let json = PAIRS.replace("\"delistTime\": null", "\"delistTime\": 1790000000000");
    let pair = first_pair(&json);
    assert!(pair.delist_time().is_some());

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&pair, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market) if market.contract_kind() == &ContractKind::Perpetual
    ));
}

#[test]
fn preserves_unknown_market_status_independently_from_api_permission() {
    let json = PAIRS.replace(
        "\"symbolStatus\": \"OPEN\"",
        "\"symbolStatus\": \"PRE_LAUNCH\"",
    );
    let pair = first_pair(&json);
    assert_eq!(
        pair.status(),
        candela_domain::instrument::TradingStatus::Unknown
    );
    assert_eq!(pair.api_trading_supported(), Some(true));

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&pair, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(catalog.current_trading_rules(listing).is_none());
    assert_eq!(
        catalog.current_listing_status(listing).unwrap().status(),
        candela_domain::instrument::TradingStatus::Unknown
    );
}

#[test]
fn publishes_suspended_futures_status_without_generic_trading_rules() {
    let suspended = PAIRS.replace("\"symbolStatus\": \"OPEN\"", "\"symbolStatus\": \"STOP\"");
    let pair = first_pair(&suspended);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&pair, &catalog, observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog.current_listing_status(listing).unwrap().status(),
        candela_domain::instrument::TradingStatus::Suspended
    );
    assert!(catalog.current_trading_rules(listing).is_none());
}
