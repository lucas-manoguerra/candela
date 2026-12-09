use std::str::FromStr;

use candela_domain::{
    instrument::{PriceIncrement, QuantityIncrement, TradingStatus},
    market_data::{Notional, Price, Volume},
};
use candela_ingestion::providers::bingx::spot::{BingxSpotParseError, BingxSpotSymbols};

const FIXTURE: &str = include_str!("fixtures/bingx_spot_symbols.json");

#[test]
fn parses_bingx_spot_symbols_and_preserves_provider_order() {
    let response = BingxSpotSymbols::parse(FIXTURE).unwrap();
    let symbols = response.symbols();
    assert_eq!(symbols.len(), 2);
    assert_eq!(symbols[0].symbol().as_str(), "BTC-USDT");
    assert_eq!(symbols[1].symbol().as_str(), "SAMPLE-USDC");
}

#[test]
fn normalizes_base_quote_rules_permissions_and_lifecycle_metadata() {
    let response = BingxSpotSymbols::parse(FIXTURE).unwrap();
    let btc = &response.symbols()[0];
    assert_eq!(btc.base_asset(), "BTC");
    assert_eq!(btc.quote_asset(), "USDT");
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.provider_status(), 1);
    assert_eq!(btc.api_state_buy(), Some(true));
    assert_eq!(btc.api_state_sell(), Some(true));
    assert_eq!(btc.display_name(), Some("BTC-USDT"));
    assert_eq!(btc.online_at_ms(), None);
    assert_eq!(btc.offline_at_ms(), None);
    assert_eq!(btc.maintenance_at_ms(), None);

    let sample = &response.symbols()[1];
    assert_eq!(sample.base_asset(), "SAMPLE");
    assert_eq!(sample.quote_asset(), "USDC");
    assert_eq!(sample.provider_status(), 10);
    assert_eq!(sample.status(), TradingStatus::Unknown);
    assert_eq!(sample.api_state_buy(), Some(true));
    assert_eq!(sample.api_state_sell(), Some(false));
    assert_eq!(sample.online_at_ms(), Some(1_735_304_400_000));
    assert_eq!(sample.maintenance_at_ms(), Some(1_735_304_400_000));
}

#[test]
fn preserves_exact_decimal_values_from_json_numbers_and_exponents() {
    let response = BingxSpotSymbols::parse(FIXTURE).unwrap();
    let btc = &response.symbols()[0];
    assert_eq!(
        btc.price_tick(),
        PriceIncrement::new(Price::from_str("0.01").unwrap()).unwrap()
    );
    assert_eq!(
        btc.quantity_step(),
        QuantityIncrement::new(Volume::from_str("0.000001").unwrap()).unwrap()
    );
    assert_eq!(
        btc.minimum_quantity().value(),
        Volume::from_str("0.0001826").unwrap()
    );
    assert_eq!(btc.minimum_notional(), Notional::from_str("0.5").unwrap());
    assert_eq!(
        btc.maximum_notional(),
        Some(Notional::from_str("7588825.16352942").unwrap())
    );

    let sample = &response.symbols()[1];
    assert_eq!(
        sample.price_tick(),
        PriceIncrement::new(Price::from_str("0.0000001").unwrap()).unwrap()
    );
    assert_eq!(sample.provider_maximum_market_notional(), Some("-1"));
}

#[test]
fn accepts_decimal_strings_and_omitted_optional_metadata() {
    let json = r#"{
        "code": "0",
        "msg": "",
        "data": {"symbols": [{
            "symbol": "ETH-USDT",
            "minQty": "0.0001",
            "maxQty": "100",
            "minNotional": "1",
            "maxNotional": "2000",
            "status": "0",
            "tickSize": "0.01",
            "stepSize": "0.0001"
        }]}
    }"#;
    let response = BingxSpotSymbols::parse(json).unwrap();
    let instrument = &response.symbols()[0];
    assert_eq!(instrument.status(), TradingStatus::Suspended);
    assert_eq!(instrument.api_state_buy(), None);
    assert_eq!(instrument.api_state_sell(), None);
    assert_eq!(
        instrument.maximum_notional(),
        Some(Notional::from_str("2000").unwrap())
    );
    assert_eq!(instrument.provider_maximum_market_notional(), None);
}

#[test]
fn rejects_api_errors_and_duplicate_symbols() {
    let api_error = r#"{"code":100400,"msg":"invalid symbol","data":{"symbols":[]}}"#;
    assert!(matches!(
        BingxSpotSymbols::parse(api_error),
        Err(BingxSpotParseError::ApiError { code, .. }) if code == "100400"
    ));

    let duplicate = r#"{"code":0,"data":{"symbols":[
        {"symbol":"BTC-USDT","minQty":0,"maxQty":1,"minNotional":1,"maxNotional":2,"status":1,"tickSize":0.1,"stepSize":0.1},
        {"symbol":"BTC-USDT","minQty":0,"maxQty":1,"minNotional":1,"maxNotional":2,"status":1,"tickSize":0.1,"stepSize":0.1}
    ]}}"#;
    assert!(matches!(
        BingxSpotSymbols::parse(duplicate),
        Err(BingxSpotParseError::DuplicateSymbol(symbol)) if symbol == "BTC-USDT"
    ));
}

#[test]
fn rejects_invalid_symbol_and_non_positive_increments() {
    let invalid_symbol = r#"{"code":0,"data":{"symbols":[
        {"symbol":"BTCUSDT","minQty":0,"maxQty":1,"minNotional":1,"maxNotional":2,"status":1,"tickSize":0.1,"stepSize":0.1}
    ]}}"#;
    assert!(matches!(
        BingxSpotSymbols::parse(invalid_symbol),
        Err(BingxSpotParseError::InvalidValue {
            field: "symbol",
            ..
        })
    ));

    let invalid_step = r#"{"code":0,"data":{"symbols":[
        {"symbol":"BTC-USDT","minQty":0,"maxQty":1,"minNotional":1,"maxNotional":2,"status":1,"tickSize":0.1,"stepSize":0}
    ]}}"#;
    assert!(matches!(
        BingxSpotSymbols::parse(invalid_step),
        Err(BingxSpotParseError::InvalidValue {
            field: "stepSize",
            ..
        })
    ));
}

#[test]
fn preserves_provider_ticker_segments_without_forcing_canonical_asset_codes() {
    let json = r#"{"code":0,"data":{"symbols":[
        {"symbol":"$RIF-USDT","minQty":1,"maxQty":100,"minNotional":1,"maxNotional":1000,"status":1,"tickSize":0.00001,"stepSize":0.1}
    ]}}"#;
    let response = BingxSpotSymbols::parse(json).unwrap();
    let instrument = &response.symbols()[0];
    assert_eq!(instrument.base_asset(), "$RIF");
    assert_eq!(instrument.quote_asset(), "USDT");
}
