use std::str::FromStr;

use candela_domain::{
    instrument::{QuantityIncrement, TradingStatus},
    market_data::{Notional, Price, Volume},
};
use candela_ingestion::providers::lbank::spot::{LbankSpotInstruments, LbankSpotParseError};

const SYMBOLS: &str = include_str!("fixtures/lbank_v3_spot_symbols.json");

#[test]
fn parses_spot_instruments_in_provider_order() {
    let response = LbankSpotInstruments::parse(SYMBOLS).unwrap();
    let instruments = response.instruments();
    assert_eq!(instruments.len(), 2);
    assert_eq!(instruments[0].symbol().as_str(), "btc_usdt");
    assert_eq!(instruments[1].symbol().as_str(), "eth_usdt");
}

#[test]
fn preserves_assets_limits_precision_and_provider_fields() {
    let response = LbankSpotInstruments::parse(SYMBOLS).unwrap();
    let btc = &response.instruments()[0];
    assert_eq!(btc.display_name(), "BTC/USDT");
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USDT");
    assert_eq!(
        btc.minimum_quantity().value(),
        Volume::from_str("0.00001").unwrap()
    );
    assert_eq!(
        btc.maximum_quantity(),
        Some(Volume::from_str("100").unwrap())
    );
    assert_eq!(btc.minimum_order_amount(), Notional::from_str("5").unwrap());
    assert_eq!(
        btc.maximum_order_amount(),
        Some(Notional::from_str("1000000").unwrap())
    );
    assert_eq!(btc.price_precision(), Price::from_str("0.01").unwrap());
    assert_eq!(
        btc.quantity_increment(),
        QuantityIncrement::new(Volume::from_str("0.00001").unwrap()).unwrap()
    );
    assert_eq!(btc.provider_status(), "online");
    assert_eq!(btc.provider_state(), 1);
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.maker_fee_rate(), "0.001");
    assert_eq!(btc.taker_fee_rate(), "0.001");
    assert_eq!(btc.buy_limit_price_ratio(), "50");
    assert_eq!(btc.sell_limit_price_ratio(), "50");
    assert_eq!(btc.next_status_change_at_ms(), None);
    let eth = &response.instruments()[1];
    assert_eq!(eth.status(), TradingStatus::Suspended);
    assert_eq!(eth.maximum_order_amount(), None);
}

#[test]
fn rejects_api_errors_wrong_category_and_duplicate_symbols() {
    let api_error = r#"{"code":400,"message":"bad request","data":{"list":[]}}"#;
    assert!(matches!(
        LbankSpotInstruments::parse(api_error),
        Err(LbankSpotParseError::ApiError { code: 400, .. })
    ));
    let wrong_category = SYMBOLS.replace("\"category\":\"spot\"", "\"category\":\"linear\"");
    assert!(matches!(
        LbankSpotInstruments::parse(&wrong_category),
        Err(LbankSpotParseError::InvalidValue {
            field: "category",
            ..
        })
    ));
    let duplicate = SYMBOLS
        .replace("\"symbol\":\"eth_usdt\"", "\"symbol\":\"btc_usdt\"")
        .replace("\"baseCoin\":\"ETH\"", "\"baseCoin\":\"BTC\"");
    assert!(
        matches!(LbankSpotInstruments::parse(&duplicate), Err(LbankSpotParseError::DuplicateSymbol(symbol)) if symbol == "btc_usdt")
    );
}

#[test]
fn rejects_invalid_symbols_increments_and_unknown_status_fails_closed() {
    let mismatched_assets = SYMBOLS.replace("btc_usdt", "btc_usdc");
    assert!(matches!(
        LbankSpotInstruments::parse(&mismatched_assets),
        Err(LbankSpotParseError::InvalidValue {
            field: "symbol",
            ..
        })
    ));
    let zero_increment = SYMBOLS.replace(
        "\"quantityPrecision\":\"0.00001\"",
        "\"quantityPrecision\":\"0\"",
    );
    assert!(matches!(
        LbankSpotInstruments::parse(&zero_increment),
        Err(LbankSpotParseError::InvalidValue {
            field: "quantityPrecision",
            ..
        })
    ));
    let zero_price_precision =
        SYMBOLS.replace("\"pricePrecision\":\"0.01\"", "\"pricePrecision\":\"0\"");
    assert!(matches!(
        LbankSpotInstruments::parse(&zero_price_precision),
        Err(LbankSpotParseError::InvalidValue {
            field: "pricePrecision",
            ..
        })
    ));
    let unknown_status = SYMBOLS.replace("\"status\":\"online\"", "\"status\":\"maintenance\"");
    let response = LbankSpotInstruments::parse(&unknown_status).unwrap();
    assert_eq!(response.instruments()[0].status(), TradingStatus::Unknown);
}

#[test]
fn preserves_zero_maximums_and_signed_maker_rebates() {
    let payload = SYMBOLS
        .replace("\"maxOrderQty\":\"100\"", "\"maxOrderQty\":\"0\"")
        .replace("\"makerFeeRate\":\"0.001\"", "\"makerFeeRate\":\"-0.0001\"");
    let response = LbankSpotInstruments::parse(&payload).unwrap();
    assert_eq!(
        response.instruments()[0].maximum_quantity(),
        Some(Volume::zero())
    );
    assert_eq!(response.instruments()[0].maker_fee_rate(), "-0.0001");
}
