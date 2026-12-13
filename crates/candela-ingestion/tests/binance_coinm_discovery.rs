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
    BinanceCoinmFuturesExchangeInfo, MarketDiscoveryBatch,
    providers::binance::coinm_discovery::{BinanceCoinmDiscoveryError, to_discovered_instrument},
};

const RESPONSE: &str = include_str!("fixtures/binance_coinm_futures_exchange_info.json");

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn catalog(register_perpetual: bool, margin_code: &str, bind_quote: bool) -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let usd = asset("asset:usd", "USD", "US Dollar");
    let usdt = asset("asset:tether", "USDT", "Tether");
    for value in [&btc, &usd, &usdt] {
        catalog.register_asset(value.clone()).unwrap();
    }
    for (code, id) in [("BTC", btc.id()), ("USDT", usdt.id())] {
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
                ExchangeAssetReference::new(Exchange::Binance, "USD").unwrap(),
                usd.id().clone(),
            )
            .unwrap();
    }

    let margin_id = match margin_code {
        "BTC" => btc.id(),
        "USDT" => usdt.id(),
        _ => panic!("unsupported test margin asset"),
    };
    if register_perpetual {
        let size =
            CanonicalContractSize::new(Volume::from_str("100").unwrap(), usd.id().clone()).unwrap();
        let terms = CanonicalDerivativeTerms::new(
            ContractKind::Perpetual,
            MarginModel::Inverse,
            margin_id.clone(),
            btc.id().clone(),
            size,
        );
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                InstrumentId::new("instrument:btc-usd-inverse-perpetual").unwrap(),
                btc.id().clone(),
                usd.id().clone(),
                terms,
            ))
            .unwrap();
    }
    catalog
}

fn first_contract(
    json: &str,
) -> candela_ingestion::providers::binance::coinm_futures::BinanceCoinmFuturesInstrument {
    BinanceCoinmFuturesExchangeInfo::parse(json)
        .unwrap()
        .symbols()[0]
        .clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_coinm_perpetual_with_usd_multiplier_and_contract_count_rules() {
    let mut catalog = catalog(true, "BTC", true);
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

    let id = InstrumentId::new("instrument:btc-usd-inverse-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(listing.exchange(), Exchange::Binance);
    assert_eq!(listing.symbol().as_str(), "BTCUSD_PERP");
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Inverse
                && market.margin_asset().as_str() == "BTC"
                && market.settlement_asset().as_str() == "BTC"
                && market.contract_kind() == &ContractKind::Perpetual
    ));

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.1");
    assert_eq!(rules.quantity_increment().value().to_string(), "1");
    assert_eq!(rules.minimum_quantity().unwrap().value().to_string(), "1");
    let expected_unit = OrderQuantityUnit::Contracts(contract.contract_size().clone());
    assert_eq!(rules.quantity_unit(), &expected_unit);
    assert_eq!(rules.status(), TradingStatus::Trading);
    assert_eq!(rules.minimum_notional(), None);
}

#[test]
fn maps_coinm_dated_future_using_exact_delivery_instant() {
    let response = BinanceCoinmFuturesExchangeInfo::parse(RESPONSE).unwrap();
    let contract = response.symbols()[1].clone();
    let expiry = contract.delivery_date().unwrap();

    let mut catalog = catalog(false, "BTC", true);
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let usd = asset("asset:usd", "USD", "US Dollar");
    let size =
        CanonicalContractSize::new(Volume::from_str("100").unwrap(), usd.id().clone()).unwrap();
    let terms = CanonicalDerivativeTerms::new(
        ContractKind::DatedFuture { expiry },
        MarginModel::Inverse,
        btc.id().clone(),
        btc.id().clone(),
        size,
    );
    let id = InstrumentId::new("instrument:btc-usd-inverse-sep20").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            id.clone(),
            btc.id().clone(),
            usd.id().clone(),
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
                && market.margin_model() == MarginModel::Inverse
    ));
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let contract = first_contract(RESPONSE);
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &catalog(true, "BTC", false),
            revision(),
            observed_at()
        ),
        Err(BinanceCoinmDiscoveryError::UnboundAsset(asset)) if asset.as_str() == "USD"
    ));
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &catalog(false, "BTC", true),
            revision(),
            observed_at()
        ),
        Err(BinanceCoinmDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn keeps_margin_asset_distinct_from_inverse_settlement_asset() {
    let json = RESPONSE.replace("\"marginAsset\":\"BTC\"", "\"marginAsset\":\"USDT\"");
    let contract = first_contract(&json);
    let mut catalog = catalog(true, "USDT", true);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    let id = InstrumentId::new("instrument:btc-usd-inverse-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Inverse
                && market.margin_asset().as_str() == "USDT"
                && market.settlement_asset().as_str() == "BTC"
    ));
}

#[test]
fn rejects_unknown_contract_lifecycle_without_inventing_perpetual_semantics() {
    let json = RESPONSE.replace(
        "\"contractType\":\"PERPETUAL\"",
        "\"contractType\":\"FUTURE_NEW_TYPE\"",
    );
    let contract = first_contract(&json);
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &catalog(true, "BTC", true),
            revision(),
            observed_at()
        ),
        Err(BinanceCoinmDiscoveryError::UnsupportedContractKind { .. })
    ));
}

#[test]
fn incomplete_price_or_standard_lot_filters_allow_listing_without_rules_snapshot() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    let filters = value["symbols"][0]["filters"].as_array_mut().unwrap();
    filters.retain(|filter| {
        filter["filterType"] != "PRICE_FILTER" && filter["filterType"] != "LOT_SIZE"
    });
    let json = serde_json::to_string(&value).unwrap();
    let contract = first_contract(&json);
    let mut catalog = catalog(true, "BTC", true);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usd-inverse-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), contract.status());
    assert_eq!(status.observed_at(), observed_at());
    assert!(catalog.current_trading_rules(listing).is_none());
}
