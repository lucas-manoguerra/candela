use std::str::FromStr;

use candela_domain::{
    instrument::TradingStatus,
    market_data::{MarketTimestamp, Price, Volume},
};
use candela_ingestion::providers::bitunix::futures::{
    BitunixFuturesPairs, BitunixFuturesParseError,
};

const PAIRS: &str = include_str!("fixtures/bitunix_futures_trading_pairs.json");

#[test]
fn parses_futures_pairs_in_provider_order() {
    let response = BitunixFuturesPairs::parse(PAIRS).unwrap();
    assert_eq!(response.pairs().len(), 2);
    assert_eq!(response.pairs()[0].symbol().as_str(), "BTCUSDT");
    assert_eq!(response.pairs()[1].symbol().as_str(), "ETHUSDT");
}

#[test]
fn preserves_base_quantity_constraints_precision_and_leverage() {
    let response = BitunixFuturesPairs::parse(PAIRS).unwrap();
    let btc = &response.pairs()[0];
    assert_eq!(btc.base_asset(), "BTC");
    assert_eq!(btc.quote_asset(), "USDT");
    assert_eq!(
        btc.minimum_trade_volume(),
        Some(Volume::from_str("0.0001").unwrap())
    );
    assert_eq!(
        btc.maximum_limit_order_volume(),
        Some(Volume::from_str("100000").unwrap())
    );
    assert_eq!(
        btc.maximum_market_order_volume(),
        Some(Volume::from_str("50000").unwrap())
    );
    assert_eq!(
        btc.minimum_buy_price_offset(),
        Some(Price::from_str("-0.95").unwrap())
    );
    assert_eq!(
        btc.maximum_sell_price_offset(),
        Some(Price::from_str("100").unwrap())
    );
    assert_eq!(btc.base_precision(), Some(4));
    assert_eq!(btc.quote_precision(), Some(1));
    assert_eq!(btc.minimum_leverage(), Some(1));
    assert_eq!(btc.maximum_leverage(), Some(125));
    assert_eq!(btc.default_leverage(), Some(20));
    assert_eq!(btc.default_margin_mode(), Some("1"));
    assert_eq!(
        btc.price_protection_scope(),
        Some(Price::from_str("0.02").unwrap())
    );
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.api_trading_supported(), Some(true));
    assert_eq!(
        btc.maximum_funding_rate(),
        Some(Price::from_str("0.3").unwrap())
    );
    assert_eq!(
        btc.minimum_funding_rate(),
        Some(Price::from_str("-0.3").unwrap())
    );
    assert_eq!(
        btc.launch_time(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_720_000_000_000_000_000).unwrap())
    );
    assert_eq!(btc.delist_time(), None);

    let eth = &response.pairs()[1];
    assert_eq!(eth.status(), TradingStatus::Suspended);
    assert_eq!(eth.api_trading_supported(), Some(false));
    assert_eq!(eth.default_margin_mode(), Some("Cross"));
    assert_eq!(eth.launch_time(), None);
    assert_eq!(
        eth.delist_time(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_790_000_000_000_000_000).unwrap())
    );
}

#[test]
fn rejects_api_errors_duplicate_symbols_and_inconsistent_leverage() {
    let api_error = r#"{"code":10001,"msg":"failed","data":[]}"#;
    assert!(matches!(
        BitunixFuturesPairs::parse(api_error),
        Err(BitunixFuturesParseError::ApiError { code, .. }) if code == "10001"
    ));

    let duplicate = PAIRS.replace(r#""symbol": "ETHUSDT""#, r#""symbol": "BTCUSDT""#);
    assert!(matches!(
        BitunixFuturesPairs::parse(&duplicate),
        Err(BitunixFuturesParseError::DuplicateSymbol(symbol)) if symbol == "BTCUSDT"
    ));

    let invalid_range = PAIRS.replace(r#""defaultLeverage": 20"#, r#""defaultLeverage": 200"#);
    assert!(matches!(
        BitunixFuturesPairs::parse(&invalid_range),
        Err(BitunixFuturesParseError::InvalidValue {
            field: "defaultLeverage",
            ..
        })
    ));
}

#[test]
fn rejects_negative_timestamps_and_preserves_unknown_status() {
    let negative_time = PAIRS.replace("1720000000000", "-1");
    assert!(matches!(
        BitunixFuturesPairs::parse(&negative_time),
        Err(BitunixFuturesParseError::InvalidValue {
            field: "launchTime",
            ..
        })
    ));

    let unknown = PAIRS.replace(
        r#""symbolStatus": "OPEN""#,
        r#""symbolStatus": "PRE_LAUNCH""#,
    );
    let response = BitunixFuturesPairs::parse(&unknown).unwrap();
    assert_eq!(response.pairs()[0].status(), TradingStatus::Unknown);
}
