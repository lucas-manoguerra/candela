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
    MarketDiscoveryBatch,
    providers::bybit::{
        linear::BybitLinearInstruments,
        linear_discovery::{BybitLinearDiscoveryError, to_discovered_instrument},
    },
};

const RESPONSE: &str = include_str!("fixtures/bybit_linear_instruments.json");

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn perpetual_catalog(register_contract: bool, bind_quote: bool) -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let usdt = asset("asset:tether", "USDT", "Tether");
    let usdc = asset("asset:usd-coin", "USDC", "USD Coin");
    catalog.register_asset(btc.clone()).unwrap();
    catalog.register_asset(usdt.clone()).unwrap();
    catalog.register_asset(usdc.clone()).unwrap();
    catalog
        .bind_asset_reference(
            ExchangeAssetReference::new(Exchange::Bybit, "BTC").unwrap(),
            btc.id().clone(),
        )
        .unwrap();
    catalog
        .bind_asset_reference(
            ExchangeAssetReference::new(Exchange::Bybit, "USDC").unwrap(),
            usdc.id().clone(),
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
    if register_contract {
        let size = CanonicalContractSize::new(Volume::from_scaled(1, 0).unwrap(), btc.id().clone())
            .unwrap();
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
) -> candela_ingestion::providers::bybit::linear::BybitLinearInstrument {
    BybitLinearInstruments::parse(json).unwrap().instruments()[0].clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}
fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_linear_perpetual_and_applies_exact_rules_atomically() {
    let mut catalog = perpetual_catalog(true, true);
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
    assert_eq!(outcome.listing_status_registered, 1);

    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), TradingStatus::Trading);
    assert_eq!(status.observed_at(), observed_at());
    assert_eq!(listing.exchange(), Exchange::Bybit);
    assert_eq!(listing.symbol().as_str(), "BTCUSDT");
    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.10");
    assert_eq!(rules.quantity_increment().value().to_string(), "0.001");
    assert_eq!(
        rules.minimum_quantity().unwrap().value().to_string(),
        "0.001"
    );
    assert_eq!(rules.quantity_unit(), &OrderQuantityUnit::BaseAsset);
    assert_eq!(rules.status(), TradingStatus::Trading);
    assert_eq!(rules.minimum_notional(), None);
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let contract = first_contract(RESPONSE);
    assert!(matches!(
        to_discovered_instrument(&contract, &perpetual_catalog(true, false), revision(), observed_at()),
        Err(BybitLinearDiscoveryError::UnboundAsset(reference)) if reference.as_str() == "USDT"
    ));
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &perpetual_catalog(false, true),
            revision(),
            observed_at()
        ),
        Err(BybitLinearDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn rejects_unknown_contract_lifecycle_without_inventing_perpetual_semantics() {
    let json = RESPONSE.replace("LinearPerpetual", "UnrecognizedContract");
    let contract = first_contract(&json);
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &perpetual_catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BybitLinearDiscoveryError::UnsupportedContractKind { .. })
    ));
}

#[test]
fn incomplete_filters_allow_listing_without_generic_rules_snapshot() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    value["result"]["list"][0]
        .as_object_mut()
        .unwrap()
        .remove("priceFilter");
    let json = serde_json::to_string(&value).unwrap();
    let contract = first_contract(&json);
    let mut catalog = perpetual_catalog(true, true);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), TradingStatus::Trading);
    assert_eq!(status.observed_at(), observed_at());
    assert!(catalog.current_trading_rules(listing).is_none());
}

#[test]
fn maps_dated_linear_future_using_exact_delivery_instant() {
    let expiry: MarketTimestamp = "2027-01-15T08:00:00Z".parse().unwrap();
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    let first = &mut value["result"]["list"][0];
    first["contractType"] = serde_json::Value::String("LinearFutures".to_owned());
    first["deliveryTime"] = serde_json::Value::String("1800000000000".to_owned());
    let json = serde_json::to_string(&value).unwrap();
    let contract = first_contract(&json);
    assert_eq!(contract.expiry(), Some(expiry));

    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:bitcoin", "BTC", "Bitcoin");
    let usdt = asset("asset:tether", "USDT", "Tether");
    let usdc = asset("asset:usd-coin", "USDC", "USD Coin");
    catalog.register_asset(btc.clone()).unwrap();
    catalog.register_asset(usdt.clone()).unwrap();
    catalog.register_asset(usdc.clone()).unwrap();
    for (code, id) in [("BTC", btc.id()), ("USDT", usdt.id())] {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bybit, code).unwrap(),
                id.clone(),
            )
            .unwrap();
    }
    let size =
        CanonicalContractSize::new(Volume::from_scaled(1, 0).unwrap(), btc.id().clone()).unwrap();
    let terms = CanonicalDerivativeTerms::new(
        ContractKind::DatedFuture { expiry },
        MarginModel::Linear,
        usdt.id().clone(),
        usdt.id().clone(),
        size,
    );
    let id = InstrumentId::new("instrument:btc-usdt-linear-jan27").unwrap();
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
        MarketProduct::Derivative(market) if market.contract_kind().expiry() == Some(expiry)
    ));
}

#[test]
fn requires_explicit_quote_denominated_settlement_asset() {
    let mut missing: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    missing["result"]["list"][0]
        .as_object_mut()
        .unwrap()
        .remove("settleCoin");
    let missing_contract = first_contract(&serde_json::to_string(&missing).unwrap());
    assert!(matches!(
        to_discovered_instrument(
            &missing_contract,
            &perpetual_catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BybitLinearDiscoveryError::MissingSettlementAsset { .. })
    ));

    let mut mismatched: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    mismatched["result"]["list"][0]["settleCoin"] = serde_json::Value::String("USDC".to_owned());
    let mismatched_contract = first_contract(&serde_json::to_string(&mismatched).unwrap());
    assert!(matches!(
        to_discovered_instrument(
            &mismatched_contract,
            &perpetual_catalog(true, true),
            revision(),
            observed_at()
        ),
        Err(BybitLinearDiscoveryError::QuoteSettlementMismatch { .. })
    ));
}
