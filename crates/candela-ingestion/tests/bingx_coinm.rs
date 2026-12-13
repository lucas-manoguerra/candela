use std::str::FromStr;

use candela_domain::{
    instrument::TradingStatus,
    market_data::{Notional, Volume},
};
use candela_ingestion::providers::bingx::coinm::{BingxCoinmContracts, BingxCoinmParseError};

const CONTRACTS: &str = include_str!("fixtures/bingx_coinm_contracts.json");

#[test]
fn parses_coinm_contracts_and_preserves_provider_order() {
    let response = BingxCoinmContracts::parse(CONTRACTS).unwrap();
    let contracts = response.contracts();
    assert_eq!(contracts.len(), 2);
    assert_eq!(contracts[0].symbol().as_str(), "BTC-USD");
    assert_eq!(contracts[1].symbol().as_str(), "ETH-USD");
}

#[test]
fn normalizes_coinm_assets_units_limits_and_lifecycle() {
    let response = BingxCoinmContracts::parse(CONTRACTS).unwrap();
    let btc = &response.contracts()[0];
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USD");
    assert_eq!(btc.settlement_asset().as_str(), "BTC");
    assert_eq!(btc.price_precision(), 1);
    assert_eq!(
        btc.minimum_contract_value_usd(),
        Notional::from_str("10").unwrap()
    );
    assert_eq!(
        btc.minimum_trade_value_usd(),
        Notional::from_str("10.00").unwrap()
    );
    assert_eq!(
        btc.minimum_quantity_contracts().value(),
        Volume::from_str("1.00000000").unwrap()
    );
    assert_eq!(btc.provider_status(), 1);
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert!(btc.listed_at().is_some());

    let eth = &response.contracts()[1];
    assert_eq!(eth.provider_status(), 7);
    assert_eq!(eth.status(), TradingStatus::Unknown);
    assert_eq!(eth.listed_at(), None);
}

#[test]
fn accepts_string_numeric_fields_and_rejects_api_errors() {
    let string_values = CONTRACTS
        .replace("\"pricePrecision\": 1", "\"pricePrecision\": \"1\"")
        .replace("\"status\": 1", "\"status\": \"1\"");
    assert!(BingxCoinmContracts::parse(&string_values).is_ok());

    let error = r#"{"code":109400,"msg":"invalid timestamp","data":[]}"#;
    assert!(matches!(
        BingxCoinmContracts::parse(error),
        Err(BingxCoinmParseError::ApiError { code, .. }) if code == "109400"
    ));
}

#[test]
fn rejects_duplicate_symbols_invalid_symbol_and_negative_values() {
    let duplicate = CONTRACTS.replace("\"ETH-USD\"", "\"BTC-USD\"");
    assert!(matches!(
        BingxCoinmContracts::parse(&duplicate),
        Err(BingxCoinmParseError::DuplicateSymbol(symbol)) if symbol == "BTC-USD"
    ));

    let invalid_symbol = CONTRACTS.replace("BTC-USD", "BTC-USDT");
    assert!(matches!(
        BingxCoinmContracts::parse(&invalid_symbol),
        Err(BingxCoinmParseError::InvalidValue {
            field: "symbol",
            ..
        })
    ));

    let negative = CONTRACTS.replace(
        "\"minTradeValue\": \"10.00\"",
        "\"minTradeValue\": \"-10.00\"",
    );
    assert!(matches!(
        BingxCoinmContracts::parse(&negative),
        Err(BingxCoinmParseError::InvalidValue {
            field: "minTradeValue",
            ..
        })
    ));

    let negative_time = CONTRACTS.replace("1713175200000", "-1");
    assert!(matches!(
        BingxCoinmContracts::parse(&negative_time),
        Err(BingxCoinmParseError::InvalidValue {
            field: "timeOnline",
            ..
        })
    ));
}
