use std::str::FromStr;

use candela_domain::{instrument::TradingStatus, market_data::Volume};
use candela_ingestion::providers::bitunix::spot::{BitunixSpotPairs, BitunixSpotParseError};

const PAIRS: &str = include_str!("fixtures/bitunix_spot_coin_pairs.json");

#[test]
fn parses_pairs_in_provider_order_and_derives_documented_request_symbols() {
    let response = BitunixSpotPairs::parse(PAIRS).unwrap();
    let pairs = response.pairs();
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0].id(), Some("1"));
    assert_eq!(pairs[0].symbol().as_str(), "BTCUSDT");
    assert_eq!(pairs[1].symbol().as_str(), "ETHUSDT");
}

#[test]
fn preserves_assets_precision_limits_and_raw_provider_metadata() {
    let response = BitunixSpotPairs::parse(PAIRS).unwrap();
    let btc = &response.pairs()[0];
    assert_eq!(btc.base_asset(), "BTC");
    assert_eq!(btc.quote_asset(), "USDT");
    assert_eq!(btc.base_precision(), Some(8));
    assert_eq!(btc.quote_precision(), Some(2));
    assert_eq!(btc.minimum_price_raw(), Some("0.01"));
    assert_eq!(
        btc.minimum_volume(),
        Some(Volume::from_str("0.001").unwrap())
    );
    assert_eq!(btc.precisions(), &["0.01".to_owned(), "0.001".to_owned()]);
    assert_eq!(btc.provider_is_open(), Some(1));
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.is_hot(), Some("1"));
    assert_eq!(btc.is_recommended(), Some("1"));
    assert_eq!(btc.is_visible(), Some("1"));
    assert_eq!(btc.trade_area(), Some("USDT"));
    assert_eq!(btc.sort_order(), Some(1));
    assert_eq!(btc.open_time(), Some("2020-01-01 00:00:00"));

    assert_eq!(response.pairs()[1].status(), TradingStatus::Suspended);
}

#[test]
fn accepts_numeric_flags_and_preserves_unknown_open_state() {
    let missing_id = PAIRS.replace(r#""id": "1","#, "");
    let without_id = BitunixSpotPairs::parse(&missing_id).unwrap();
    assert_eq!(without_id.pairs()[0].id(), None);

    let numeric = PAIRS
        .replace(r#""isOpen": "1""#, r#""isOpen": 1"#)
        .replace(r#""isOpen": "0""#, r#""isOpen": 7"#);
    let response = BitunixSpotPairs::parse(&numeric).unwrap();
    assert_eq!(response.pairs()[0].status(), TradingStatus::Trading);
    assert_eq!(response.pairs()[1].status(), TradingStatus::Unknown);
}

#[test]
fn rejects_api_errors_duplicate_ids_symbols_and_invalid_values() {
    let api_error = r#"{"code":"10001","msg":"failed","data":[]}"#;
    assert!(matches!(
        BitunixSpotPairs::parse(api_error),
        Err(BitunixSpotParseError::ApiError { code, .. }) if code == "10001"
    ));

    let duplicate_id = PAIRS.replace(r#""id": "2""#, r#""id": "1""#);
    assert!(matches!(
        BitunixSpotPairs::parse(&duplicate_id),
        Err(BitunixSpotParseError::DuplicateId(id)) if id == "1"
    ));

    let duplicate_symbol = PAIRS.replace(r#""base": "ETH""#, r#""base": "BTC""#);
    assert!(matches!(
        BitunixSpotPairs::parse(&duplicate_symbol),
        Err(BitunixSpotParseError::DuplicateSymbol(symbol)) if symbol == "BTCUSDT"
    ));

    let invalid_precision = PAIRS.replace(r#""basePrecision": "8""#, r#""basePrecision": "-1""#);
    assert!(matches!(
        BitunixSpotPairs::parse(&invalid_precision),
        Err(BitunixSpotParseError::InvalidValue {
            field: "basePrecision",
            ..
        })
    ));
}
