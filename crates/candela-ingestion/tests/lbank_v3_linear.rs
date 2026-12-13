use std::str::FromStr;

use candela_domain::{
    instrument::{QuantityIncrement, TradingStatus},
    market_data::{Notional, Price, Volume},
};
use candela_ingestion::providers::lbank::linear::{LbankLinearInstruments, LbankLinearParseError};

const SYMBOLS: &str = include_str!("fixtures/lbank_v3_linear_symbols.json");

#[test]
fn parses_linear_instruments_in_provider_order() {
    let response = LbankLinearInstruments::parse(SYMBOLS).unwrap();
    assert_eq!(response.instruments().len(), 2);
    assert_eq!(response.instruments()[0].symbol().as_str(), "BTCUSDT");
    assert_eq!(response.instruments()[1].symbol().as_str(), "ETHUSDT");
}

#[test]
fn preserves_linear_market_metadata_and_native_quantity_constraints() {
    let response = LbankLinearInstruments::parse(SYMBOLS).unwrap();
    let btc = &response.instruments()[0];
    assert_eq!(btc.display_name(), "BTC-USDT Perpetual");
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USDT");
    assert_eq!(
        btc.minimum_quantity().value(),
        Volume::from_str("0.00001").unwrap()
    );
    assert_eq!(
        btc.maximum_quantity(),
        Some(Volume::from_str("50").unwrap())
    );
    assert_eq!(btc.minimum_order_amount(), Notional::from_str("5").unwrap());
    assert_eq!(btc.price_precision(), Price::from_str("0.01").unwrap());
    assert_eq!(
        btc.quantity_increment(),
        QuantityIncrement::new(Volume::from_str("0.00001").unwrap()).unwrap()
    );
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.maker_fee_rate(), "-0.00001");
    assert_eq!(btc.taker_fee_rate(), "0.0004");
    assert_eq!(btc.next_status_change_at_ms(), None);

    let eth = &response.instruments()[1];
    assert_eq!(eth.status(), TradingStatus::Suspended);
    assert_eq!(eth.next_status_change_at_ms(), Some(1_796_827_200_000));
}

#[test]
fn rejects_api_errors_wrong_category_and_duplicate_symbols() {
    let api_error = r#"{"code":400,"message":"bad request","data":{"list":[]}}"#;
    assert!(matches!(
        LbankLinearInstruments::parse(api_error),
        Err(LbankLinearParseError::ApiError { code: 400, .. })
    ));
    let wrong_category = SYMBOLS.replace(r#""category":"linear""#, r#""category":"spot""#);
    assert!(matches!(
        LbankLinearInstruments::parse(&wrong_category),
        Err(LbankLinearParseError::InvalidValue {
            field: "category",
            ..
        })
    ));
    let duplicate = SYMBOLS
        .replace(r#""symbol":"ETHUSDT""#, r#""symbol":"BTCUSDT""#)
        .replace(r#""baseCoin":"ETH""#, r#""baseCoin":"BTC""#);
    assert!(
        matches!(LbankLinearInstruments::parse(&duplicate), Err(LbankLinearParseError::DuplicateSymbol(symbol)) if symbol == "BTCUSDT")
    );
}

#[test]
fn rejects_mismatched_symbols_invalid_precision_and_unknown_status() {
    let mismatched_symbol = SYMBOLS.replace("BTCUSDT", "BTCUSDC");
    assert!(matches!(
        LbankLinearInstruments::parse(&mismatched_symbol),
        Err(LbankLinearParseError::InvalidValue {
            field: "symbol",
            ..
        })
    ));
    let zero_step = SYMBOLS.replace(
        r#""quantityPrecision":"0.00001""#,
        r#""quantityPrecision":"0""#,
    );
    assert!(matches!(
        LbankLinearInstruments::parse(&zero_step),
        Err(LbankLinearParseError::InvalidValue {
            field: "quantityPrecision",
            ..
        })
    ));
    let unknown_status = SYMBOLS.replace(r#""status":"online""#, r#""status":"unknown""#);
    let response = LbankLinearInstruments::parse(&unknown_status).unwrap();
    assert_eq!(response.instruments()[0].status(), TradingStatus::Unknown);
}
