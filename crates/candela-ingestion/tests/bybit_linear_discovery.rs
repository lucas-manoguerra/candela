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

fn prepared_trading_page_request() -> (
    candela_ingestion::MarketDiscoveryPartitionPlanExecution,
    candela_ingestion::MarketDiscoveryPreparedPageRequest,
) {
    use candela_ingestion::{
        MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope, MarketDiscoveryMarketFamily,
        MarketDiscoveryQueryDescriptor, MarketDiscoveryQueryParameter, MarketDiscoveryScope,
        bybit_linear_partition_plan,
    };

    let plan = bybit_linear_partition_plan().unwrap();
    let execution = candela_ingestion::MarketDiscoveryPartitionPlanExecution::new(&plan);
    let scope = MarketDiscoveryScope::new(
        Exchange::Bybit,
        MarketDiscoveryMarketFamily::LinearDerivatives,
        MarketDiscoveryCoverage::Filtered,
    );
    let effective = MarketDiscoveryEffectiveQueryScope::new(
        scope,
        [
            MarketDiscoveryQueryParameter::new("category", "linear").unwrap(),
            MarketDiscoveryQueryParameter::new("limit", "1000").unwrap(),
            MarketDiscoveryQueryParameter::new("status", "Trading").unwrap(),
        ],
    )
    .unwrap();
    let descriptor = MarketDiscoveryQueryDescriptor::new(
        candela_ingestion::BYBIT_LINEAR_INSTRUMENTS_OPERATION_ID,
        effective,
    )
    .unwrap();
    let request = execution
        .partition("status:Trading")
        .unwrap()
        .prepare_page_request(descriptor)
        .unwrap();

    (execution, request)
}

fn trading_only_response() -> String {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    let trading = value["result"]["list"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|instrument| instrument["status"] == "Trading")
        .cloned()
        .collect::<Vec<_>>();
    value["result"]["list"] = serde_json::Value::Array(trading);
    serde_json::to_string(&value).unwrap()
}

#[test]
fn converts_and_applies_a_complete_validated_page_before_recording_its_cursor() {
    let (mut execution, request) = prepared_trading_page_request();
    let response = trading_only_response();
    let page = candela_ingestion::BybitLinearInstrumentsPage::parse(&response, &request).unwrap();
    let mut catalog = perpetual_catalog(true, true);

    let batch = page
        .to_discovery_batch(&catalog, revision(), observed_at())
        .unwrap();
    let outcome = batch.apply(&mut catalog).unwrap();
    page.record_in(&mut execution).unwrap();

    assert_eq!(outcome.records_processed, 1);
    assert_eq!(
        execution
            .partition("status:Trading")
            .unwrap()
            .expected_cursor(),
        Some("first%3DBIOUSDT%26last%3DBIOUSDT")
    );
    assert_eq!(
        execution.status(),
        candela_ingestion::MarketDiscoveryPartitionPlanExecutionStatus::Pending
    );
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(
        catalog.current_listing_status(listing).unwrap().status(),
        TradingStatus::Trading
    );
}

#[test]
fn page_mapping_failure_returns_no_batch_and_does_not_advance_partition_cursor() {
    let (execution, request) = prepared_trading_page_request();
    let mut value: serde_json::Value = serde_json::from_str(&trading_only_response()).unwrap();
    let mut second = value["result"]["list"][0].clone();
    second["symbol"] = serde_json::Value::String("ETHUSDT".to_owned());
    second["baseCoin"] = serde_json::Value::String("ETH".to_owned());
    second.as_object_mut().unwrap().remove("symbolId");
    value["result"]["list"].as_array_mut().unwrap().push(second);
    let json = serde_json::to_string(&value).unwrap();
    let page = candela_ingestion::BybitLinearInstrumentsPage::parse(&json, &request).unwrap();

    let error = page
        .to_discovery_batch(&perpetual_catalog(true, true), revision(), observed_at())
        .unwrap_err();

    assert!(matches!(
        error,
        candela_ingestion::BybitLinearInstrumentsPageDiscoveryError::Instrument {
            instrument_index: 1,
            source: BybitLinearDiscoveryError::UnboundAsset(reference),
        } if reference.as_str() == "ETH"
    ));
    assert_eq!(
        execution
            .partition("status:Trading")
            .unwrap()
            .expected_cursor(),
        None
    );
}
