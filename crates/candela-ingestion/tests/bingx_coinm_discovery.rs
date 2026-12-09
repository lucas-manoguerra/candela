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
    providers::bingx::{
        coinm::BingxCoinmContracts,
        coinm_discovery::{BingxCoinmDiscoveryError, to_discovered_instrument},
    },
};

const CONTRACTS: &str = include_str!("fixtures/bingx_coinm_contracts.json");

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn register_contract(
    catalog: &mut MarketCatalog,
    base: &Asset,
    usd: &Asset,
    instrument_id: &str,
    face_value_usd: &str,
) {
    let contract_size =
        CanonicalContractSize::new(Volume::from_str(face_value_usd).unwrap(), usd.id().clone())
            .unwrap();
    let terms = CanonicalDerivativeTerms::new(
        ContractKind::Perpetual,
        MarginModel::Inverse,
        base.id().clone(),
        base.id().clone(),
        contract_size,
    );
    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            InstrumentId::new(instrument_id).unwrap(),
            base.id().clone(),
            usd.id().clone(),
            terms,
        ))
        .unwrap();
}

fn catalog(bind_usd: bool) -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let eth = asset("asset:ethereum", "ETH", "Ether");
    let usd = asset("asset:usd", "USD", "US Dollar");
    for value in [&btc, &eth, &usd] {
        catalog.register_asset(value.clone()).unwrap();
    }
    for (code, id) in [("BTC", btc.id()), ("ETH", eth.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bingx, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    if bind_usd {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bingx, "USD").unwrap(),
                usd.id().clone(),
            )
            .unwrap();
    }
    register_contract(
        &mut catalog,
        &btc,
        &usd,
        "instrument:btc-usd-bingx-coinm",
        "100",
    );
    register_contract(
        &mut catalog,
        &eth,
        &usd,
        "instrument:eth-usd-bingx-coinm",
        "10",
    );
    catalog
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T19:00:00Z".parse().unwrap()
}

fn contracts() -> BingxCoinmContracts {
    BingxCoinmContracts::parse(CONTRACTS).unwrap()
}

#[test]
fn maps_coinm_contracts_with_explicit_symbol_specific_face_values() {
    let response = contracts();
    let btc = &response.contracts()[0];
    let eth = &response.contracts()[1];
    let mut catalog = catalog(true);

    let btc_discovery = to_discovered_instrument(
        btc,
        &catalog,
        Volume::from_str("100").unwrap(),
        observed_at(),
    )
    .unwrap();
    let eth_discovery = to_discovered_instrument(
        eth,
        &catalog,
        Volume::from_str("10").unwrap(),
        observed_at(),
    )
    .unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![btc_discovery, eth_discovery])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 2);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 2);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 2);

    let btc_id = InstrumentId::new("instrument:btc-usd-bingx-coinm").unwrap();
    let btc_listing = catalog.listings_for(&btc_id).next().unwrap();
    assert_eq!(btc_listing.exchange(), Exchange::Bingx);
    assert_eq!(btc_listing.symbol().as_str(), "BTC-USD");
    assert!(matches!(
        btc_listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Inverse
                && market.margin_asset().as_str() == "BTC"
                && market.settlement_asset().as_str() == "BTC"
                && market.contract_kind() == &ContractKind::Perpetual
    ));
    assert!(catalog.current_trading_rules(btc_listing).is_none());
    let btc_status = catalog.current_listing_status(btc_listing).unwrap();
    assert_eq!(btc_status.status(), btc.status());
    assert_eq!(btc_status.observed_at(), observed_at());

    let eth_id = InstrumentId::new("instrument:eth-usd-bingx-coinm").unwrap();
    let eth_listing = catalog.listings_for(&eth_id).next().unwrap();
    assert_eq!(eth_listing.symbol().as_str(), "ETH-USD");
    assert!(catalog.current_trading_rules(eth_listing).is_none());
    let eth_status = catalog.current_listing_status(eth_listing).unwrap();
    assert_eq!(eth_status.status(), eth.status());
    assert_eq!(eth_status.observed_at(), observed_at());

    assert_eq!(
        btc.minimum_quantity_contracts().value().to_string(),
        "1.00000000"
    );
    assert_eq!(btc.minimum_contract_value_usd().to_string(), "10");
    assert_eq!(eth.minimum_quantity_contracts().value().to_string(), "0.1");
    assert_eq!(eth.minimum_contract_value_usd().to_string(), "1.5");
}

#[test]
fn requires_explicit_asset_bindings_and_registered_exact_contract_value() {
    let response = contracts();
    let btc = &response.contracts()[0];
    assert!(matches!(
        to_discovered_instrument(btc, &catalog(false), Volume::from_str("100").unwrap(), observed_at()),
        Err(BingxCoinmDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USD"
    ));

    let wrong_face_value = catalog(true);
    let error = to_discovered_instrument(
        btc,
        &wrong_face_value,
        Volume::from_str("10").unwrap(),
        observed_at(),
    );
    assert!(matches!(
        error,
        Err(BingxCoinmDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn rejects_non_positive_face_value() {
    let response = contracts();
    let btc = &response.contracts()[0];
    assert!(matches!(
        to_discovered_instrument(
            btc,
            &catalog(true),
            Volume::from_str("0").unwrap(),
            observed_at()
        ),
        Err(BingxCoinmDiscoveryError::InvalidContractSize(_))
    ));
}
