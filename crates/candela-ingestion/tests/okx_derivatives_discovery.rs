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
    MarketDiscoveryBatch, OkxDerivativeInstruments, OkxDerivativeType,
    providers::okx::derivatives_discovery::{
        OkxDerivativeDiscoveryError, to_discovered_instrument,
    },
};

const SWAPS: &str = include_str!("fixtures/okx_swap_instruments.json");
const FUTURES: &str = include_str!("fixtures/okx_futures_instruments.json");

fn asset(code: &str) -> Asset {
    Asset::new(
        AssetId::new(format!("asset:{}", code.to_ascii_lowercase())).unwrap(),
        AssetCode::new(code).unwrap(),
        code,
    )
    .unwrap()
}

fn catalog(
    contract: &candela_ingestion::providers::okx::derivatives::OkxDerivativeInstrument,
    instrument_id: &str,
    register: bool,
    bind_assets: bool,
) -> MarketCatalog {
    let (base_code, quote_code) = contract.underlying().split_once('-').unwrap();
    let base = asset(base_code);
    let quote = asset(quote_code);
    let settlement = asset(contract.settlement_asset().as_str());
    let denomination = asset(contract.contract_value().asset().as_str());
    let mut catalog = MarketCatalog::new();
    for value in [&base, &quote, &settlement, &denomination] {
        catalog.register_asset(value.clone()).unwrap();
    }

    if bind_assets {
        for value in [&base, &quote, &settlement, &denomination] {
            catalog
                .bind_asset_reference(
                    ExchangeAssetReference::new(Exchange::Okx, value.code().as_str()).unwrap(),
                    value.id().clone(),
                )
                .unwrap();
        }
    }

    if register {
        let model = contract.margin_model().unwrap();
        let size = CanonicalContractSize::new(
            contract.contract_value().amount(),
            denomination.id().clone(),
        )
        .unwrap();
        let terms = CanonicalDerivativeTerms::new(
            contract.contract_kind().clone(),
            model,
            settlement.id().clone(),
            settlement.id().clone(),
            size,
        );
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                InstrumentId::new(instrument_id).unwrap(),
                base.id().clone(),
                quote.id().clone(),
                terms,
            ))
            .unwrap();
    }
    catalog
}

fn first_swap(
    json: &str,
) -> candela_ingestion::providers::okx::derivatives::OkxDerivativeInstrument {
    OkxDerivativeInstruments::parse(json, OkxDerivativeType::Swap)
        .unwrap()
        .instruments()[0]
        .clone()
}

fn first_future(
    json: &str,
) -> candela_ingestion::providers::okx::derivatives::OkxDerivativeInstrument {
    OkxDerivativeInstruments::parse(json, OkxDerivativeType::Futures)
        .unwrap()
        .instruments()[0]
        .clone()
}

fn revision() -> RulesRevision {
    RulesRevision::new(1).unwrap()
}

fn observed_at() -> MarketTimestamp {
    "2026-12-09T18:00:00Z".parse().unwrap()
}

#[test]
fn maps_linear_swap_with_base_denominated_contract_count_rules() {
    let contract = first_swap(SWAPS);
    let mut catalog = catalog(
        &contract,
        "instrument:btc-usdt-linear-perpetual",
        true,
        true,
    );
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
    assert_eq!(status.status(), contract.status());
    assert_eq!(status.observed_at(), observed_at());
    assert_eq!(listing.exchange(), Exchange::Okx);
    assert_eq!(listing.symbol().as_str(), "BTC-USDT-SWAP");
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Linear
                && market.margin_asset().as_str() == "USDT"
                && market.settlement_asset().as_str() == "USDT"
                && market.contract_kind() == &ContractKind::Perpetual
    ));

    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(rules.price_increment().value().to_string(), "0.1");
    assert_eq!(rules.quantity_increment().value().to_string(), "0.01");
    assert_eq!(
        rules.minimum_quantity().unwrap().value().to_string(),
        "0.01"
    );
    assert_eq!(
        rules.quantity_unit(),
        &OrderQuantityUnit::Contracts(contract.contract_value().clone())
    );
    assert_eq!(rules.status(), TradingStatus::Trading);
    assert_eq!(rules.minimum_notional(), None);
}

#[test]
fn maps_inverse_swap_with_quote_denominated_contract_count_rules() {
    let response = OkxDerivativeInstruments::parse(SWAPS, OkxDerivativeType::Swap).unwrap();
    let contract = response.instruments()[1].clone();
    let mut catalog = catalog(
        &contract,
        "instrument:btc-usd-inverse-perpetual",
        true,
        true,
    );
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    let id = InstrumentId::new("instrument:btc-usd-inverse-perpetual").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert_eq!(listing.symbol().as_str(), "BTC-USD-SWAP");
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.margin_model() == MarginModel::Inverse
                && market.margin_asset().as_str() == "BTC"
                && market.settlement_asset().as_str() == "BTC"
    ));
    let rules = catalog.current_trading_rules(listing).unwrap();
    assert_eq!(
        rules.quantity_unit(),
        &OrderQuantityUnit::Contracts(contract.contract_value().clone())
    );
    assert_eq!(
        rules.quantity_unit(),
        &OrderQuantityUnit::Contracts(
            candela_domain::instrument::ContractSize::new(
                Volume::from_str("100").unwrap(),
                AssetCode::new("USD").unwrap(),
            )
            .unwrap()
        )
    );
    assert_eq!(rules.status(), TradingStatus::Suspended);
}

#[test]
fn maps_dated_linear_future_using_exact_expiry() {
    let contract = first_future(FUTURES);
    let expiry = contract.contract_kind().expiry().unwrap();
    let mut catalog = catalog(&contract, "instrument:btc-usdt-linear-future", true, true);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();

    let id = InstrumentId::new("instrument:btc-usdt-linear-future").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market)
            if market.contract_kind().expiry() == Some(expiry)
                && market.margin_model() == MarginModel::Linear
    ));
    assert_eq!(
        catalog.current_trading_rules(listing).unwrap().status(),
        TradingStatus::PreLaunch
    );
}

#[test]
fn keeps_xperp_as_perpetual_and_preserves_pre_market_state() {
    let xperp = FUTURES
        .replace("BTC-USDT-270625", "BTC-USDT-XPERP")
        .replace("\"ruleType\": \"normal\"", "\"ruleType\": \"xperp\"")
        .replace("\"expTime\": \"1813900800000\"", "\"expTime\": \"\"");
    let contract = first_future(&xperp);
    assert_eq!(contract.contract_kind(), &ContractKind::Perpetual);
    assert_eq!(contract.pre_market_switch_time(), None);

    let mut catalog = catalog(&contract, "instrument:btc-usdt-linear-xperp", true, true);
    let discovered =
        to_discovered_instrument(&contract, &catalog, revision(), observed_at()).unwrap();
    MarketDiscoveryBatch::new(vec![discovered])
        .apply(&mut catalog)
        .unwrap();
    let id = InstrumentId::new("instrument:btc-usdt-linear-xperp").unwrap();
    let listing = catalog.listings_for(&id).next().unwrap();
    assert!(matches!(
        listing.product(),
        MarketProduct::Derivative(market) if market.contract_kind() == &ContractKind::Perpetual
    ));
}

#[test]
fn requires_explicit_asset_bindings_and_registered_canonical_identity() {
    let contract = first_swap(SWAPS);
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &catalog(&contract, "instrument:btc-usdt-linear-perpetual", true, false),
            revision(),
            observed_at()
        ),
        Err(OkxDerivativeDiscoveryError::UnboundAsset(reference))
            if reference.as_str() == "BTC"
    ));
    assert!(matches!(
        to_discovered_instrument(
            &contract,
            &catalog(
                &contract,
                "instrument:btc-usdt-linear-perpetual",
                false,
                true
            ),
            revision(),
            observed_at()
        ),
        Err(OkxDerivativeDiscoveryError::CanonicalDerivativeNotRegistered { .. })
    ));
}

#[test]
fn rejects_unknown_models_inconsistent_settlement_and_non_unit_multipliers() {
    let unknown_model_json = SWAPS.replace("\"ctType\": \"linear\"", "\"ctType\": \"future_type\"");
    let unknown_model = first_swap(&unknown_model_json);
    assert!(matches!(
        to_discovered_instrument(
            &unknown_model,
            &catalog(&unknown_model, "unused", false, true),
            revision(),
            observed_at()
        ),
        Err(OkxDerivativeDiscoveryError::UnsupportedMarginModel { .. })
    ));

    let wrong_settlement_json = SWAPS.replace("\"settleCcy\": \"USDT\"", "\"settleCcy\": \"BTC\"");
    let wrong_settlement = first_swap(&wrong_settlement_json);
    assert!(matches!(
        to_discovered_instrument(
            &wrong_settlement,
            &catalog(&wrong_settlement, "unused", false, true),
            revision(),
            observed_at()
        ),
        Err(OkxDerivativeDiscoveryError::SettlementAssetMismatch { .. })
    ));

    let multiplier_json = SWAPS.replace("\"ctMult\": \"1\"", "\"ctMult\": \"2\"");
    let multiplier = first_swap(&multiplier_json);
    assert!(matches!(
        to_discovered_instrument(
            &multiplier,
            &catalog(&multiplier, "unused", false, true),
            revision(),
            observed_at()
        ),
        Err(OkxDerivativeDiscoveryError::UnsupportedContractMultiplier { .. })
    ));
}

#[test]
fn rejects_unrecognized_underlying_pair_and_contract_value_denomination() {
    let underlying_json = SWAPS.replace("\"uly\": \"BTC-USDT\"", "\"uly\": \"BTCUSDT\"");
    let underlying = first_swap(&underlying_json);
    assert!(matches!(
        to_discovered_instrument(
            &underlying,
            &MarketCatalog::new(),
            revision(),
            observed_at()
        ),
        Err(OkxDerivativeDiscoveryError::InvalidUnderlying { .. })
    ));

    let denomination_json = SWAPS.replace("\"ctValCcy\": \"BTC\"", "\"ctValCcy\": \"USD\"");
    let denomination = first_swap(&denomination_json);
    assert!(matches!(
        to_discovered_instrument(
            &denomination,
            &catalog(&denomination, "unused", false, true),
            revision(),
            observed_at()
        ),
        Err(OkxDerivativeDiscoveryError::ContractValueDenominationMismatch { .. })
    ));
}
