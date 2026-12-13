use std::str::FromStr;

use candela_domain::{
    instrument::TradingStatus,
    market_data::{Notional, Volume},
};
use candela_ingestion::providers::bingx::usdm::{
    BingxUsdmContracts, BingxUsdmParseError, trading_rules::BingxUsdmTradingRules,
};

const CONTRACTS: &str = include_str!("fixtures/bingx_usdm_contracts.json");
const RULES: &str = include_str!("fixtures/bingx_usdm_trading_rules.json");

#[test]
fn parses_contracts_and_preserves_provider_response_order() {
    let response = BingxUsdmContracts::parse(CONTRACTS).unwrap();
    let contracts = response.contracts();
    assert_eq!(contracts.len(), 2);
    assert_eq!(contracts[0].contract_id(), "100");
    assert_eq!(contracts[0].symbol().as_str(), "BTC-USDT");
    assert_eq!(contracts[1].contract_id(), "101");
    assert_eq!(contracts[1].symbol().as_str(), "ETH-USDT");
}

#[test]
fn normalizes_contract_identity_constraints_and_permissions() {
    let response = BingxUsdmContracts::parse(CONTRACTS).unwrap();
    let btc = &response.contracts()[0];
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.settlement_asset().as_str(), "USDT");
    assert_eq!(btc.provider_contract_size(), "0.0001");
    assert_eq!(btc.quantity_precision(), 4);
    assert_eq!(btc.price_precision(), 1);
    assert_eq!(
        btc.minimum_quantity().value(),
        Volume::from_str("0.0001").unwrap()
    );
    assert_eq!(btc.minimum_notional(), Notional::from_str("2").unwrap());
    assert_eq!(btc.maximum_long_leverage(), Some(125));
    assert_eq!(btc.maximum_short_leverage(), Some(125));
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.provider_status(), 1);
    assert_eq!(btc.api_state_open(), Some(true));
    assert_eq!(btc.api_state_close(), Some(true));
    assert_eq!(btc.broker_state(), Some(false));
    assert_eq!(btc.ensure_trigger(), Some(true));
    assert_eq!(btc.maker_fee_rate(), Some("0.0002"));
    assert_eq!(btc.taker_fee_rate(), Some("0.0005"));
    assert_eq!(btc.trigger_fee_rate(), Some("0.00050000"));
    assert_eq!(btc.launch_at_ms(), Some(1_586_275_200_000));
    assert_eq!(btc.maintenance_at_ms(), None);
    assert_eq!(btc.offline_at_ms(), None);
    assert_eq!(btc.display_name(), Some("BTC-USDT"));

    let eth = &response.contracts()[1];
    assert_eq!(eth.api_state_close(), Some(false));
    assert_eq!(eth.ensure_trigger(), Some(false));
}

#[test]
fn parses_json_exponent_decimal_without_binary_float_conversion() {
    let json = CONTRACTS.replace("\"makerFeeRate\": 0.0002", "\"makerFeeRate\": 2e-4");
    let response = BingxUsdmContracts::parse(&json).unwrap();
    assert_eq!(response.contracts()[0].maker_fee_rate(), Some("0.0002"));
}

#[test]
fn preserves_unknown_status_and_rejects_duplicate_ids_or_symbols() {
    let unknown = CONTRACTS.replacen("\"status\": 1", "\"status\": 7", 1);
    let parsed = BingxUsdmContracts::parse(&unknown).unwrap();
    assert_eq!(parsed.contracts()[0].provider_status(), 7);
    assert_eq!(parsed.contracts()[0].status(), TradingStatus::Unknown);

    let duplicate_id = CONTRACTS.replace("\"contractId\": \"101\"", "\"contractId\": \"100\"");
    assert!(matches!(
        BingxUsdmContracts::parse(&duplicate_id),
        Err(BingxUsdmParseError::DuplicateContractId(id)) if id == "100"
    ));

    let duplicate_symbol =
        CONTRACTS.replace("\"symbol\": \"ETH-USDT\"", "\"symbol\": \"BTC-USDT\"");
    assert!(matches!(
        BingxUsdmContracts::parse(&duplicate_symbol),
        Err(BingxUsdmParseError::DuplicateSymbol(symbol)) if symbol == "BTC-USDT"
    ));
}

#[test]
fn rejects_api_errors_invalid_contract_size_and_negative_timestamps() {
    let api_error = r#"{"code":109400,"msg":"invalid timestamp","data":[]}"#;
    assert!(matches!(
        BingxUsdmContracts::parse(api_error),
        Err(BingxUsdmParseError::ApiError { code, .. }) if code == "109400"
    ));

    let invalid_size = CONTRACTS.replace("\"size\": \"0.0001\"", "\"size\": \"0\"");
    assert!(matches!(
        BingxUsdmContracts::parse(&invalid_size),
        Err(BingxUsdmParseError::InvalidValue { field: "size", .. })
    ));

    let negative_time = CONTRACTS.replace("1586275200000", "-1");
    assert!(matches!(
        BingxUsdmContracts::parse(&negative_time),
        Err(BingxUsdmParseError::InvalidValue {
            field: "launchTime",
            ..
        })
    ));
}

#[test]
fn parses_separate_trading_rules_with_explicit_quantity_and_notional_units() {
    let rules = BingxUsdmTradingRules::parse(RULES).unwrap();
    assert_eq!(rules.provider_timestamp_ms(), Some(1_796_823_779_179));
    assert_eq!(
        rules.minimum_quantity().value(),
        Volume::from_str("0.0001").unwrap()
    );
    assert_eq!(
        rules.minimum_notional_usdt(),
        Notional::from_str("2.0").unwrap()
    );
    assert_eq!(rules.maximum_open_orders(), Some(200));
    assert_eq!(rules.protection_threshold(), Some("0.05"));
    assert_eq!(rules.buy_maximum_price_ratio(), Some("1.1"));
    assert_eq!(rules.buy_minimum_price_ratio(), Some("0.2"));
    assert_eq!(rules.sell_maximum_price_ratio(), Some("5"));
    assert_eq!(rules.sell_minimum_price_ratio(), Some("0.9"));
    assert_eq!(rules.market_price_ratio(), Some("0.005"));
}

#[test]
fn accepts_rules_without_optional_limits_and_rejects_api_errors() {
    let minimal = r#"{"code":"0","msg":"","data":{"minSizeCoin":"0.01","minSizeUsd":"5"}}"#;
    let rules = BingxUsdmTradingRules::parse(minimal).unwrap();
    assert_eq!(rules.provider_timestamp_ms(), None);
    assert_eq!(rules.maximum_open_orders(), None);
    assert_eq!(rules.market_price_ratio(), None);

    let api_error = r#"{"code":109400,"msg":"timestamp expired","data":{}}"#;
    assert!(matches!(
        BingxUsdmTradingRules::parse(api_error),
        Err(BingxUsdmParseError::ApiError { code, .. }) if code == "109400"
    ));
}
