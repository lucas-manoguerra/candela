use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, CanonicalInstrument,
        ExchangeAssetReference, InstrumentId, MarketCatalog, OrderQuantityUnit, RulesRevision,
        TradingStatus,
    },
    market::{AssetCode, ContractKind, Exchange, MarginModel, MarketProduct},
    market_data::{MarketTimestamp, Volume},
};
use candela_ingestion::{
    BinanceUmContractKind, BinanceUmFuturesExchangeInfo, MarketDiscoveryBatch,
    providers::binance::um_discovery::{BinanceUmDiscoveryError, to_discovered_instrument},
};

const RESPONSE: &str = include_str!("fixtures/binance_um_futures_exchange_info.json");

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
    let usdt = asset("asset:tether", "USDT", "Tether");
    let usdc = asset("asset:usd-coin", "USDC", "USD Coin");
    for value in [&btc, &usdt, &usdc] {
        catalog.register_asset(value.clone()).unwrap();
    }
    for (code, id) in [("BTC", btc.id()), ("USDC", usdc.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Binance, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    if bind_quote {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Binance, "USDT").unwrap(),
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

fn first_contract(
    json: &str,
) -> candela_ingestion::providers::binance::um_futures::BinanceUmFuturesInstrument {
    BinanceUmFuturesExchangeInfo::parse(json).unwrap().symbols()[0].clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_usdm_perpetual_with_quote_margin_and_base_quantity_rules() {
    let mut catalog = catalog(true, true);
    let contract = first_contract(RESPONSE);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 1);

    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(listing.exchange(), Exchange::Binance);
    assert_eq!(listing.symbol().as_str(), "BTCUSDT");
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Linear
                && market.margin_asset().as_str() == "USDT"
                && market.settlement_asset().as_str() == "USDT"
                && market.contract_kind() == &ContractKind::Perpetual
    ));

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.1000");
    assert_eq!(rules.quantity_increment().value().to_string(), "0.001");
    assert_eq!(
        rules.minimum_quantity().unwrap().value().to_string(),
        "0.001"
    );
    assert_eq!(rules.quantity_unit(), &OrderQuantityUnit::BaseAsset);
    assert_eq!(rules.minimum_notional().unwrap().value().to_string(), "5");
    assert_eq!(rules.minimum_notional().unwrap().asset().as_str(), "USDT");
    assert_eq!(rules.status(), TradingStatus::Trading);
}

#[test]
fn maps_dated_usdm_future_using_exact_delivery_instant() {
    let response = BinanceUmFuturesExchangeInfo::parse(RESPONSE).unwrap();
    let contract = response.symbols()[1].clone();
    assert_eq!(
        contract.contract_kind(),
        Some(&BinanceUmContractKind::CurrentQuarter)
    );
    let expiry = contract.delivery_date().unwrap();

    let mut catalog = catalog(false, true);
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let usdt = asset("asset:tether", "USDT", "Tether");
    let size =
        CanonicalContractSize::new(Volume::from_str("1").unwrap(), btc.id().clone()).unwrap();
    let terms = CanonicalDerivativeTerms::new(
        ContractKind::DatedFuture { expiry },
        MarginModel::Linear,
        usdt.id().clone(),
        usdt.id().clone(),
        size,
    );
    let id = InstrumentId::new("instrument:btc-usdt-linear-mar25").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            id.clone(),
            btc.id().clone(),
            usdt.id().clone(),
            terms,
        ))
        .unwrap();

    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.contract_kind().expiry() == Some(expiry)
                && market.margin_model() == MarginModel::Linear
    ));
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let contract = first_contract(RESPONSE);
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(true, false), revision(), observed_at()),
        Err(BinanceUmDiscoveryError::UnboundAsset(asset)) if asset.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(false, true), revision(), observed_at()),
        Err(BinanceUmDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn rejects_margin_asset_that_differs_from_quote_asset() {
    let json = RESPONSE.replace("\"marginAsset\": \"USDT\"", "\"marginAsset\": \"USDC\"");
    let contract = first_contract(&json);
    assert!(matches!(
        to_discovered_instrument(&contract, &catalog(true, true), revision(), observed_at()),
        Err(BinanceUmDiscoveryError::QuoteMarginMismatch { .. })
    ));
}

#[test]
fn rejects_unknown_and_perpetual_delivering_lifecycles() {
    let unknown = RESPONSE.replace(
        "\"contractType\": \"PERPETUAL\"",
        "\"contractType\": \"FUTURE_NEW_TYPE\"",
    );
    let unknown_contract = first_contract(&unknown);
    assert!(matches!(
        to_discovered_instrument(
            &unknown_contract,
            &catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BinanceUmDiscoveryError::UnsupportedContractKind { .. })
    ));

    let delivering = RESPONSE.replace(
        "\"contractType\": \"PERPETUAL\"",
        "\"contractType\": \"PERPETUAL_DELIVERING\"",
    );
    let delivering_contract = first_contract(&delivering);
    assert!(matches!(
        to_discovered_instrument(
            &delivering_contract,
            &catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BinanceUmDiscoveryError::UnsupportedContractKind { .. })
    ));
}

#[test]
fn incomplete_price_or_standard_lot_rules_allow_listing_without_snapshot() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    let filters = value["symbols"][0]["filters"].as_array_mut().unwrap();
    filters.retain(|filter| {
        filter["filterType"] != "PRICE_FILTER" && filter["filterType"] != "LOT_SIZE"
    });
    let json = serde_json::to_string(&value).unwrap();
    let contract = first_contract(&json);
    let mut catalog = catalog(true, true);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), contract.status());
    assert_eq!(status.observed_at(), observed_at());
    assert!(catalog.current_trading_rules(listing).is_none());
}
