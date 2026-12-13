use candela_domain::instrument::TradingStatus;
use candela_ingestion::{OkxSpotInstruments, OkxSpotParseError};

const FIXTURE: &str = include_str!("fixtures/okx_spot_instruments.json");

#[test]
fn parses_spot_assets_and_exact_quantity_rules() {
    let response = OkxSpotInstruments::parse(FIXTURE).unwrap();
    assert_eq!(response.instruments().len(), 2);
    let btc = &response.instruments()[0];
    assert_eq!(btc.instrument_id().as_str(), "BTC-USDT");
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USDT");
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.provider_state(), "live");
    assert_eq!(btc.rule_type(), "normal");
    assert_eq!(btc.price_tick().value().to_string(), "0.1");
    assert_eq!(btc.quantity_step().value().to_string(), "0.00000001");
    assert_eq!(btc.minimum_quantity().value().to_string(), "0.00001");
    assert_eq!(
        btc.maximum_limit_quantity().unwrap().to_string(),
        "9999999999"
    );
    assert_eq!(
        btc.maximum_market_size_usdt().unwrap().to_string(),
        "1000000"
    );
    assert_eq!(
        btc.maximum_limit_amount_usd().unwrap().to_string(),
        "1000000"
    );
    assert_eq!(
        btc.maximum_market_amount_usd().unwrap().to_string(),
        "1000000"
    );

    let eth = &response.instruments()[1];
    assert_eq!(eth.status(), TradingStatus::PreLaunch);
    assert_eq!(eth.rule_type(), "pre_market");
    assert_eq!(eth.maximum_market_size_usdt(), None);
}

#[test]
fn preserves_unknown_states_without_assuming_tradability() {
    let json = FIXTURE.replace("\"state\": \"live\"", "\"state\": \"future_state\"");
    let response = OkxSpotInstruments::parse(&json).unwrap();
    assert_eq!(response.instruments()[0].provider_state(), "future_state");
    assert_eq!(response.instruments()[0].status(), TradingStatus::Unknown);
}

#[test]
fn rejects_api_errors_and_non_spot_payloads() {
    let api_error = r#"{"code":"51000","msg":"Parameter error","data":[]}"#;
    assert!(matches!(
        OkxSpotInstruments::parse(api_error),
        Err(OkxSpotParseError::ApiError { code, .. }) if code == "51000"
    ));
    let wrong_type = FIXTURE.replace("\"instType\": \"SPOT\"", "\"instType\": \"SWAP\"");
    assert!(matches!(
        OkxSpotInstruments::parse(&wrong_type),
        Err(OkxSpotParseError::InvalidValue {
            field: "instType",
            ..
        })
    ));
}

#[test]
fn rejects_duplicate_ids_and_invalid_increments() {
    let duplicate = FIXTURE.replace("ETH-USDT", "BTC-USDT");
    assert!(matches!(
        OkxSpotInstruments::parse(&duplicate),
        Err(OkxSpotParseError::DuplicateInstrument(_))
    ));
    let zero_tick = FIXTURE.replace("\"tickSz\": \"0.1\"", "\"tickSz\": \"0\"");
    assert!(matches!(
        OkxSpotInstruments::parse(&zero_tick),
        Err(OkxSpotParseError::InvalidValue {
            field: "tickSz",
            ..
        })
    ));
    let negative_minimum = FIXTURE.replace("\"minSz\": \"0.00001\"", "\"minSz\": \"-1\"");
    assert!(matches!(
        OkxSpotInstruments::parse(&negative_minimum),
        Err(OkxSpotParseError::InvalidValue { field: "minSz", .. })
    ));
}

#[test]
fn maps_documented_non_trading_states_conservatively() {
    for state in ["suspend", "rebase", "post_only", "test", "settling"] {
        let json = FIXTURE.replace("\"state\": \"live\"", &format!("\"state\": \"{state}\""));
        let response = OkxSpotInstruments::parse(&json).unwrap();
        assert_eq!(
            response.instruments()[0].status(),
            TradingStatus::Suspended,
            "{state}"
        );
    }

    let expired = FIXTURE.replace("\"state\": \"live\"", "\"state\": \"expired\"");
    let response = OkxSpotInstruments::parse(&expired).unwrap();
    assert_eq!(response.instruments()[0].status(), TradingStatus::Delisted);
}
