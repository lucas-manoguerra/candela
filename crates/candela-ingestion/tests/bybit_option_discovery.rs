use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, CanonicalInstrument,
        ExchangeAssetReference, InstrumentId, MarketCatalog, OrderQuantityUnit, RulesRevision,
        TradingStatus,
    },
    market::{
        AssetCode, ContractKind, DerivativeOptionType, Exchange, MarginModel, MarketProduct,
        OptionContractTerms, OptionExerciseStyle, OptionSettlementStyle, StrikePrice,
    },
    market_data::{MarketTimestamp, Price, Volume},
};
use candela_ingestion::{
    MarketDiscoveryBatch,
    providers::bybit::{
        option::BybitOptionInstruments,
        option_discovery::{BybitOptionDiscoveryError, to_discovered_instrument},
    },
};

const RESPONSE: &str = include_str!("fixtures/bybit_option_instruments.json");

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn catalog_with_assets(register_option: bool, bind_settlement: bool) -> MarketCatalog {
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
    if bind_settlement {
        catalog
            .bind_asset_reference(
                ExchangeAssetReference::new(Exchange::Bybit, "USDT").unwrap(),
                usdt.id().clone(),
            )
            .unwrap();
    }

    if register_option {
        let expiry = "2027-03-27T08:00:00Z".parse::<MarketTimestamp>().unwrap();
        let option_terms = OptionContractTerms::new(
            expiry,
            StrikePrice::new(Price::from_str("70000").unwrap()).unwrap(),
            DerivativeOptionType::Put,
            OptionExerciseStyle::European,
            OptionSettlementStyle::CashSettled,
        );
        let size = CanonicalContractSize::new(Volume::from_scaled(1, 0).unwrap(), btc.id().clone())
            .unwrap();
        let terms = CanonicalDerivativeTerms::new(
            ContractKind::Option {
                terms: option_terms,
            },
            MarginModel::Linear,
            usdt.id().clone(),
            usdt.id().clone(),
            size,
        );
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                InstrumentId::new("instrument:btc-usdt-27mar27-70000-put").unwrap(),
                btc.id().clone(),
                usdt.id().clone(),
                terms,
            ))
            .unwrap();
    }
    catalog
}

fn first_option() -> candela_ingestion::providers::bybit::option::BybitOptionInstrument {
    BybitOptionInstruments::parse(RESPONSE)
        .unwrap()
        .instruments()[0]
        .clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2027-03-01T00:00:00Z".parse().unwrap()
}

#[test]
fn maps_bybit_option_to_existing_canonical_identity_and_applies_discovery_atomically() {
    let mut catalog = catalog_with_assets(true, true);
    let option = first_option();
    let discovered =
        to_discovered_instrument(&option, &catalog, revision(), observed_at()).unwrap();

    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    assert_eq!(outcome.records_processed, 1);
    assert_eq!(outcome.assets_registered, 0);
    assert_eq!(outcome.instruments_registered, 0);
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 1);
    assert_eq!(outcome.listing_status_registered, 1);
    assert_eq!(catalog.listing_count(), 1);

    let id = InstrumentId::new("instrument:btc-usdt-27mar27-70000-put").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), TradingStatus::Trading);
    assert_eq!(status.observed_at(), observed_at());
    let MarketProduct::Derivative(derivative) = listing.product() else {
        panic!("expected derivative option listing");
    };
    assert_eq!(
        derivative
            .contract_kind()
            .option_terms()
            .unwrap()
            .option_type(),
        DerivativeOptionType::Put
    );
    assert_eq!(
        derivative
            .contract_kind()
            .option_terms()
            .unwrap()
            .strike()
            .value(),
        Price::from_str("70000").unwrap()
    );

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.revision().get(), 1);
    assert_eq!(rules.observed_at(), observed_at());
    assert_eq!(rules.quantity_unit(), &OrderQuantityUnit::BaseAsset);
    assert_eq!(rules.status(), TradingStatus::Trading);
    assert_eq!(
        rules.minimum_quantity().unwrap().value(),
        Volume::from_str("0.01").unwrap()
    );
    assert_eq!(
        rules.quantity_increment().value(),
        Volume::from_str("0.01").unwrap()
    );
}

#[test]
fn refuses_to_guess_unbound_assets_or_create_missing_canonical_options() {
    let option = first_option();
    let catalog = catalog_with_assets(true, false);
    assert!(matches!(
        to_discovered_instrument(&option, &catalog, revision(), observed_at()),
        Err(BybitOptionDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "USDT"
    ));

    let catalog = catalog_with_assets(false, true);
    assert!(matches!(
        to_discovered_instrument(&option, &catalog, revision(), observed_at()),
        Err(BybitOptionDiscoveryError::CanonicalOptionNotRegistered(_))
    ));
}

#[test]
fn rejects_unknown_option_type_missing_strike_and_missing_settlement_asset() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    value["result"]["list"][0]["optionsType"] = serde_json::json!("Barrier");
    let json = serde_json::to_string(&value).unwrap();
    let option = BybitOptionInstruments::parse(&json).unwrap().instruments()[0].clone();
    let catalog = catalog_with_assets(true, true);
    assert!(matches!(
        to_discovered_instrument(&option, &catalog, revision(), observed_at()),
        Err(BybitOptionDiscoveryError::UnknownOptionType { .. })
    ));

    let no_strike = RESPONSE.replace("BTC-27MAR27-70000-P-USDT", "BTCOPTIONTRADE");
    let option = BybitOptionInstruments::parse(&no_strike)
        .unwrap()
        .instruments()[0]
        .clone();
    assert!(matches!(
        to_discovered_instrument(&option, &catalog, revision(), observed_at()),
        Err(BybitOptionDiscoveryError::MissingStrike(_))
    ));

    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    value["result"]["list"][0]["settleCoin"] = serde_json::Value::Null;
    let json = serde_json::to_string(&value).unwrap();
    let option = BybitOptionInstruments::parse(&json).unwrap().instruments()[0].clone();
    assert!(matches!(
        to_discovered_instrument(&option, &catalog, revision(), observed_at()),
        Err(BybitOptionDiscoveryError::MissingSettlementAsset { .. })
    ));
}

#[test]
fn rejects_unsupported_settlement_and_undenominated_minimum_notional() {
    let mut catalog = catalog_with_assets(true, true);
    let usdc = asset("asset:usd-coin", "USDC", "USD Coin");
    catalog.register_asset(usdc.clone()).unwrap();
    catalog
        .bind_asset_reference(
            ExchangeAssetReference::new(Exchange::Bybit, "USDC").unwrap(),
            usdc.id().clone(),
        )
        .unwrap();

    let mismatch = RESPONSE.replace("\"settleCoin\": \"USDT\"", "\"settleCoin\": \"USDC\"");
    let option = BybitOptionInstruments::parse(&mismatch)
        .unwrap()
        .instruments()[0]
        .clone();
    assert!(matches!(
        to_discovered_instrument(&option, &catalog, revision(), observed_at()),
        Err(BybitOptionDiscoveryError::QuoteSettlementMismatch { .. })
    ));

    let notional = RESPONSE.replace(
        "\"minOrderQty\": \"0.01\"",
        "\"minOrderQty\": \"0.01\", \"minNotionalValue\": \"5\"",
    );
    let option = BybitOptionInstruments::parse(&notional)
        .unwrap()
        .instruments()[0]
        .clone();
    assert!(matches!(
        to_discovered_instrument(&option, &catalog, revision(), observed_at()),
        Err(BybitOptionDiscoveryError::UndenominatedMinimumNotional(_))
    ));
}

#[test]
fn allows_discovery_without_rules_when_provider_filters_are_incomplete() {
    let response = RESPONSE.replace(
        "\"priceFilter\": {",
        "\"priceFilter\": null, \"unusedPriceFilter\": {",
    );
    let option = BybitOptionInstruments::parse(&response)
        .unwrap()
        .instruments()[0]
        .clone();
    let mut catalog = catalog_with_assets(true, true);
    let discovered =
        to_discovered_instrument(&option, &catalog, revision(), observed_at()).unwrap();
    let outcome = MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    assert_eq!(outcome.listings_processed, 1);
    assert_eq!(outcome.trading_rules_registered, 0);
    assert_eq!(outcome.listing_status_registered, 1);
    let id = InstrumentId::new("instrument:btc-usdt-27mar27-70000-put").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    let status = catalog.current_listing_status(listing).unwrap();
    assert_eq!(status.status(), TradingStatus::Trading);
    assert_eq!(status.observed_at(), observed_at());
    assert!(catalog.current_trading_rules(listing).is_none());
}
