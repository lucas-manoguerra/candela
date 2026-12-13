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
    providers::bingx::usdm::BingxUsdmContracts,
    providers::bingx::usdm_discovery::{BingxUsdmDiscoveryError, to_discovered_instrument},
};

const CONTRACTS: &str = include_str!("fixtures/bingx_usdm_contracts.json");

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
                ExchangeAssetReference::new(Exchange::Bingx, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bingx, "USDT").unwrap(),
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

fn first_contract(json: &str) -> candela_ingestion::providers::bingx::usdm::BingxUsdmContract {
    BingxUsdmContracts::parse(json).unwrap().contracts()[0].clone()
}

#[test]
fn maps_usdm_perpetual_without_inventing_precision_based_trading_rules() {
    let contract = first_contract(CONTRACTS);
    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&contract, &catalog, observed_at()).unwrap();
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
    assert_eq!(listing.exchange(), Exchange::Bingx);
    assert_eq!(listing.symbol().as_str(), "BTC-USDT");
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Linear
                && market.margin_asset().as_str() == "USDT"
                && market.settlement_asset().as_str() == "USDT"
                && market.contract_kind() == &ContractKind::Perpetual
    ));

    assert_eq!(contract.provider_contract_size(), "0.0001");
    assert_eq!(contract.quantity_precision(), 4);
    assert_eq!(contract.price_precision(), 1);
    assert_eq!(contract.minimum_quantity().value().to_string(), "0.0001");
    assert_eq!(contract.minimum_notional().to_string(), "2");
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), contract.status());
    assert_eq!(status.observed_at(), observed_at());
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let contract = first_contract(CONTRACTS);
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(true, false), observed_at()),
        Err(BingxUsdmDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(false, true), observed_at()),
        Err(BingxUsdmDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn verifies_symbol_base_and_quote_against_explicit_contract_metadata() {
    let base_mismatch =
        CONTRACTS.replacen("\"symbol\": \"BTC-USDT\"", "\"symbol\": \"ETH-USDC\"", 1);
    let contract = first_contract(&base_mismatch);
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(true, true), observed_at()),
        Err(BingxUsdmDiscoveryError::BaseAssetMismatch { .. })
    ));

    let quote_mismatch = CONTRACTS.replace("\"symbol\": \"BTC-USDT\"", "\"symbol\": \"BTC-USDC\"");
    let contract = first_contract(&quote_mismatch);
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(true, true), observed_at()),
        Err(BingxUsdmDiscoveryError::QuoteSettlementMismatch { .. })
    ));
}

#[test]
fn preserves_unknown_status_and_side_permissions_without_assuming_tradability() {
    let unknown = CONTRACTS.replacen("\"status\": 1", "\"status\": 7", 1);
    let contract = first_contract(&unknown);
    assert_eq!(contract.provider_status(), 7);
    assert_eq!(
        contract.status(),
        candela_domain::instrument::TradingStatus::Unknown
    );
    assert_eq!(contract.api_state_open(), Some(true));
    assert_eq!(contract.api_state_close(), Some(true));

    let mut catalog = catalog(true, true);
    let discovered = to_discovered_instrument(&contract, &catalog, observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(
        matches!(listing.product(), MarketProduct::Derivative(market) if market.margin_model() == MarginModel::Linear)
    );
    assert!(catalog.current_trading_rules(listing).is_none());
    assert_eq!(
        catalog.current_listing_status(listing).unwrap().status(),
        candela_domain::instrument::TradingStatus::Unknown,
    );
}

#[test]
fn rejects_malformed_provider_symbol_pairs() {
    let malformed = CONTRACTS.replace("\"symbol\": \"BTC-USDT\"", "\"symbol\": \"BTCUSDT\"");
    let contract = first_contract(&malformed);
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(true, true), observed_at()),
        Err(BingxUsdmDiscoveryError::InvalidSymbol { .. })
    ));
}
