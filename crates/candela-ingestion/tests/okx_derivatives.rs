use candela_domain::{
    instrument::TradingStatus,
    market::{ContractKind, MarginModel, MarketProduct},
};
use candela_ingestion::{OkxDerivativeInstruments, OkxDerivativeParseError, OkxDerivativeType};

const SWAPS: &str = include_str!("fixtures/okx_swap_instruments.json");
const FUTURES: &str = include_str!("fixtures/okx_futures_instruments.json");

#[test]
fn parses_linear_and_inverse_swaps_with_explicit_contract_denominations() {
    let response = OkxDerivativeInstruments::parse(SWAPS, OkxDerivativeType::Swap).unwrap();
    assert_eq!(response.instrument_type(), OkxDerivativeType::Swap);
    assert_eq!(response.instruments().len(), 2);

    let linear = &response.instruments()[0];
    assert_eq!(linear.instrument_id().as_str(), "BTC-USDT-SWAP");
    assert_eq!(linear.instrument_family(), "BTC-USDT");
    assert_eq!(linear.underlying(), "BTC-USDT");
    assert_eq!(linear.margin_model(), Some(MarginModel::Linear));
    assert_eq!(linear.settlement_asset().as_str(), "USDT");
    assert_eq!(linear.contract_value().amount().to_string(), "0.01");
    assert_eq!(linear.contract_value().asset().as_str(), "BTC");
    assert_eq!(linear.contract_multiplier(), Some("1"));
    assert_eq!(linear.contract_kind(), &ContractKind::Perpetual);
    assert_eq!(linear.provider_expiry_or_offline_time(), None);
    assert!(
        matches!(linear.market_product(), Some(MarketProduct::Derivative(market))
        if market.margin_model() == MarginModel::Linear
            && market.margin_asset().as_str() == "USDT"
            && market.settlement_asset().as_str() == "USDT")
    );
    assert_eq!(linear.quantity_step().value().to_string(), "0.01");
    assert_eq!(linear.minimum_quantity().value().to_string(), "0.01");
    assert_eq!(
        linear.maximum_market_quantity().unwrap().to_string(),
        "500000"
    );
    assert_eq!(
        linear.maximum_twap_quantity().unwrap().to_string(),
        "200000"
    );
    assert_eq!(
        linear.maximum_iceberg_quantity().unwrap().to_string(),
        "100000"
    );
    assert_eq!(
        linear.maximum_trigger_quantity().unwrap().to_string(),
        "100000"
    );

    let inverse = &response.instruments()[1];
    assert_eq!(inverse.margin_model(), Some(MarginModel::Inverse));
    assert_eq!(inverse.settlement_asset().as_str(), "BTC");
    assert_eq!(inverse.contract_value().amount().to_string(), "100");
    assert_eq!(inverse.contract_value().asset().as_str(), "USD");
    assert_eq!(inverse.contract_multiplier(), None);
    assert_eq!(inverse.status(), TradingStatus::Suspended);
    assert!(
        matches!(inverse.market_product(), Some(MarketProduct::Derivative(market))
        if market.margin_model() == MarginModel::Inverse
            && market.margin_asset().as_str() == "BTC")
    );
}

#[test]
fn parses_dated_linear_and_inverse_futures_using_exp_time() {
    let response = OkxDerivativeInstruments::parse(FUTURES, OkxDerivativeType::Futures).unwrap();
    assert_eq!(response.instruments().len(), 2);
    for instrument in response.instruments() {
        let ContractKind::DatedFuture { expiry } = instrument.contract_kind() else {
            panic!("FUTURES instrument must have a dated expiry");
        };
        assert_eq!(expiry.as_unix_nanoseconds(), 1_813_900_800_000_000_000);
        assert_eq!(instrument.provider_expiry_or_offline_time(), Some(*expiry));
    }
    assert_eq!(
        response.instruments()[0].margin_model(),
        Some(MarginModel::Linear)
    );
    assert_eq!(
        response.instruments()[1].margin_model(),
        Some(MarginModel::Inverse)
    );
    assert_eq!(response.instruments()[0].status(), TradingStatus::PreLaunch);
    assert_eq!(response.instruments()[0].maximum_leverage(), Some("125"));
    assert_eq!(
        response.instruments()[0].daily_settlement_enabled(),
        Some(true)
    );
    assert_eq!(
        response.instruments()[1].daily_settlement_enabled(),
        Some(false)
    );
}

#[test]
fn keeps_xperp_as_perpetual_even_when_endpoint_is_futures() {
    let xperp = FUTURES
        .replace("BTC-USDT-270625", "BTC-USDT-XPERP")
        .replace("\"ruleType\": \"normal\"", "\"ruleType\": \"xperp\"")
        .replace("\"expTime\": \"1813900800000\"", "\"expTime\": \"\"");
    let response = OkxDerivativeInstruments::parse(&xperp, OkxDerivativeType::Futures).unwrap();
    assert_eq!(
        response.instruments()[0].contract_kind(),
        &ContractKind::Perpetual
    );
}

#[test]
fn preserves_unknown_contract_types_and_states_without_fabricating_market_terms() {
    let json = SWAPS
        .replace("\"ctType\": \"linear\"", "\"ctType\": \"future_type\"")
        .replace("\"state\": \"live\"", "\"state\": \"future_state\"");
    let response = OkxDerivativeInstruments::parse(&json, OkxDerivativeType::Swap).unwrap();
    let instrument = &response.instruments()[0];
    assert_eq!(instrument.provider_contract_type(), "future_type");
    assert_eq!(instrument.margin_model(), None);
    assert_eq!(instrument.market_product(), None);
    assert_eq!(instrument.status(), TradingStatus::Unknown);
    assert_eq!(instrument.provider_state(), "future_state");
}

#[test]
fn rejects_wrong_endpoint_duplicate_ids_invalid_contract_values_and_missing_expiry() {
    let wrong_type = SWAPS.replace("\"instType\": \"SWAP\"", "\"instType\": \"SPOT\"");
    assert!(matches!(
        OkxDerivativeInstruments::parse(&wrong_type, OkxDerivativeType::Swap),
        Err(OkxDerivativeParseError::InvalidValue {
            field: "instType",
            ..
        })
    ));
    let duplicate = SWAPS.replace("BTC-USD-SWAP", "BTC-USDT-SWAP");
    assert!(matches!(
        OkxDerivativeInstruments::parse(&duplicate, OkxDerivativeType::Swap),
        Err(OkxDerivativeParseError::DuplicateInstrument(_))
    ));
    let zero_contract = SWAPS.replace("\"ctVal\": \"0.01\"", "\"ctVal\": \"0\"");
    assert!(matches!(
        OkxDerivativeInstruments::parse(&zero_contract, OkxDerivativeType::Swap),
        Err(OkxDerivativeParseError::InvalidValue { field: "ctVal", .. })
    ));
    let no_expiry = FUTURES.replace("\"expTime\": \"1813900800000\"", "\"expTime\": \"\"");
    assert!(matches!(
        OkxDerivativeInstruments::parse(&no_expiry, OkxDerivativeType::Futures),
        Err(OkxDerivativeParseError::MissingDatedExpiry)
    ));
}

#[test]
fn rejects_negative_quantity_limits_and_invalid_expiry_timestamps() {
    let negative_limit = SWAPS.replace("\"maxLmtSz\": \"1000000\"", "\"maxLmtSz\": \"-1\"");
    assert!(matches!(
        OkxDerivativeInstruments::parse(&negative_limit, OkxDerivativeType::Swap),
        Err(OkxDerivativeParseError::InvalidValue {
            field: "maxLmtSz",
            ..
        })
    ));
    let invalid_expiry = FUTURES.replace("1813900800000", "not-a-timestamp");
    assert!(matches!(
        OkxDerivativeInstruments::parse(&invalid_expiry, OkxDerivativeType::Futures),
        Err(OkxDerivativeParseError::InvalidValue {
            field: "expTime",
            ..
        })
    ));
}

#[test]
fn rejects_provider_api_errors() {
    let response = r#"{"code":"51000","msg":"Parameter error","data":[]}"#;
    assert!(matches!(
        OkxDerivativeInstruments::parse(response, OkxDerivativeType::Swap),
        Err(OkxDerivativeParseError::ApiError { code, .. }) if code == "51000"
    ));
}

#[test]
fn identifies_pre_market_xperp_from_its_switch_time_without_fabricating_expiry() {
    let xperp = FUTURES
        .replace("\"ruleType\": \"normal\"", "\"ruleType\": \"pre_market\"")
        .replace("\"expTime\": \"1813900800000\"", "\"expTime\": \"\"")
        .replace(
            "\"preMktSwTime\": \"\"",
            "\"preMktSwTime\": \"1813900800000\"",
        );
    let response = OkxDerivativeInstruments::parse(&xperp, OkxDerivativeType::Futures).unwrap();
    let instrument = &response.instruments()[0];
    assert_eq!(instrument.contract_kind(), &ContractKind::Perpetual);
    assert_eq!(instrument.provider_expiry_or_offline_time(), None);
    assert_eq!(
        instrument
            .pre_market_switch_time()
            .unwrap()
            .as_unix_nanoseconds(),
        1_813_900_800_000_000_000
    );
}
