use std::str::FromStr;

use candela_domain::{
    instrument::{PriceIncrement, TradingStatus},
    market_data::{Notional, Price, Volume},
};
use candela_ingestion::providers::bybit::spot::{BybitSpotInstruments, BybitSpotParseError};

const RESPONSE: &str = include_str!("fixtures/bybit_spot_instruments.json");

#[test]
fn parses_spot_instruments_in_provider_order() {
    let response = BybitSpotInstruments::parse(RESPONSE).unwrap();
    assert_eq!(response.instruments().len(), 2);
    assert_eq!(response.instruments()[0].symbol().as_str(), "BTCUSDT");
    assert_eq!(response.instruments()[1].symbol().as_str(), "NVDAUSDT");
    assert_eq!(response.next_page_cursor(), None);
}

#[test]
fn preserves_assets_provider_identity_and_raw_capabilities() {
    let response = BybitSpotInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    assert_eq!(btc.symbol_id(), 9);
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USDT");
    assert_eq!(btc.symbol_type(), Some(""));
    assert_eq!(btc.legacy_innovation(), Some("0"));
    assert_eq!(btc.provider_status(), "Trading");
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.margin_trading(), Some("utaOnly"));
    assert_eq!(btc.special_treatment_tag(), Some("0"));
}

#[test]
fn parses_exact_lot_price_and_risk_constraints() {
    let response = BybitSpotInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    let lot = btc.lot_size_filter().unwrap();
    assert_eq!(lot.base_precision.as_deref(), Some("0.000001"));
    assert_eq!(lot.quote_precision.as_deref(), Some("0.0000001"));
    assert_eq!(
        lot.deprecated_minimum_order_quantity,
        Some(Volume::from_str("0.000011").unwrap())
    );
    assert_eq!(
        lot.deprecated_maximum_order_quantity,
        Some(Volume::from_str("83").unwrap())
    );
    assert_eq!(
        lot.minimum_order_amount,
        Some(Notional::from_str("5").unwrap())
    );
    assert_eq!(
        lot.deprecated_maximum_order_amount,
        Some(Notional::from_str("8000000").unwrap())
    );
    assert_eq!(
        lot.maximum_limit_order_quantity,
        Some(Volume::from_str("83").unwrap())
    );
    assert_eq!(
        lot.maximum_market_order_quantity,
        Some(Volume::from_str("41.5").unwrap())
    );
    assert_eq!(
        lot.post_only_maximum_limit_order_size,
        Some(Volume::from_str("60000").unwrap())
    );
    assert_eq!(
        btc.price_filter().unwrap().tick_size,
        PriceIncrement::new(Price::from_str("0.1").unwrap()).unwrap()
    );
    let risk = btc.risk_parameters().unwrap();
    assert_eq!(risk.price_limit_ratio_x.as_deref(), Some("0.005"));
    assert_eq!(risk.price_limit_ratio_y.as_deref(), Some("0.01"));
}

#[test]
fn preserves_xstock_multiplier_without_applying_conversion() {
    let response = BybitSpotInstruments::parse(RESPONSE).unwrap();
    let xstock = &response.instruments()[1];
    assert_eq!(xstock.symbol_type(), Some("xstocks"));
    assert_eq!(
        xstock.xstock_multiplier(),
        Some(Price::from_str("1000").unwrap())
    );
    assert_eq!(xstock.margin_trading(), Some("none"));
    assert_eq!(xstock.special_treatment_tag(), Some("1"));
    assert_eq!(xstock.status(), TradingStatus::Trading);
}

#[test]
fn maps_unknown_status_conservatively_and_accepts_missing_optional_filters() {
    let json = RESPONSE.replace("\"status\": \"Trading\"", "\"status\": \"FUTURE_STATUS\"");
    let parsed = BybitSpotInstruments::parse(&json).unwrap();
    assert_eq!(parsed.instruments()[0].status(), TradingStatus::Unknown);

    let minimal = r#"{"retCode":0,"result":{"category":"spot","list":[{"symbolId":1,"symbol":"ABCUSDT","baseCoin":"ABC","quoteCoin":"USDT","status":"Trading"}]}}"#;
    let parsed = BybitSpotInstruments::parse(minimal).unwrap();
    assert!(parsed.instruments()[0].lot_size_filter().is_none());
    assert!(parsed.instruments()[0].price_filter().is_none());
}

#[test]
fn rejects_api_errors_wrong_category_duplicates_and_invalid_values() {
    let api_error = r#"{"retCode":10001,"retMsg":"failed","result":{"category":"spot","list":[]}}"#;
    assert!(
        matches!(BybitSpotInstruments::parse(api_error), Err(BybitSpotParseError::ApiError { code, .. }) if code == "10001")
    );

    let wrong_category = RESPONSE.replace("\"category\": \"spot\"", "\"category\": \"linear\"");
    assert!(matches!(
        BybitSpotInstruments::parse(&wrong_category),
        Err(BybitSpotParseError::InvalidValue {
            field: "result.category",
            ..
        })
    ));

    let duplicate_symbol = RESPONSE.replace("\"symbolId\": 77", "\"symbolId\": 9");
    assert!(matches!(
        BybitSpotInstruments::parse(&duplicate_symbol),
        Err(BybitSpotParseError::DuplicateSymbolId(9))
    ));

    let invalid_tick = RESPONSE.replace("\"tickSize\": \"0.1\"", "\"tickSize\": \"0\"");
    assert!(matches!(
        BybitSpotInstruments::parse(&invalid_tick),
        Err(BybitSpotParseError::InvalidValue {
            field: "tickSize",
            ..
        })
    ));

    let invalid_multiplier = RESPONSE.replace(
        "\"xstockMultiplier\": \"1000\"",
        "\"xstockMultiplier\": \"0\"",
    );
    assert!(matches!(
        BybitSpotInstruments::parse(&invalid_multiplier),
        Err(BybitSpotParseError::InvalidValue {
            field: "xstockMultiplier",
            ..
        })
    ));
}

#[test]
fn preserves_optional_future_cursor_without_claiming_spot_pagination() {
    let json = RESPONSE.replace(
        "\"category\": \"spot\",",
        "\"category\": \"spot\",\n    \"nextPageCursor\": \"future-token\",",
    );
    let parsed = BybitSpotInstruments::parse(&json).unwrap();
    assert_eq!(parsed.next_page_cursor(), Some("future-token"));
}
