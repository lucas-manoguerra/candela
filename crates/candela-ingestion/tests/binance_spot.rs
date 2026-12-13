use candela_domain::instrument::TradingStatus;
use candela_ingestion::{
    BinanceNotionalFilterKind, BinanceSpotExchangeInfo, BinanceSpotParseError,
};

const FIXTURE: &str = include_str!("fixtures/binance_spot_exchange_info.json");

#[test]
fn parses_spot_symbols_and_preserves_exact_filter_semantics() {
    let response = BinanceSpotExchangeInfo::parse(FIXTURE).unwrap();
    assert_eq!(response.symbols().len(), 2);

    let btc = &response.symbols()[0];
    assert_eq!(btc.symbol().as_str(), "BTCUSDT");
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USDT");
    assert_eq!(btc.provider_status(), "TRADING");
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert!(btc.spot_trading_allowed());
    assert_eq!(
        btc.price_increment().unwrap().value().to_string(),
        "0.01000000"
    );
    assert_eq!(
        btc.quantity_increment().unwrap().value().to_string(),
        "0.00001000"
    );
    assert_eq!(
        btc.minimum_quantity().unwrap().value().to_string(),
        "0.00001000"
    );
    assert_eq!(btc.price_filter().unwrap().minimum_price, None);
    assert_eq!(
        btc.price_filter()
            .unwrap()
            .maximum_price
            .unwrap()
            .to_string(),
        "1000000.00000000"
    );

    let market_lot = btc.market_lot_size().unwrap();
    assert_eq!(market_lot.step_size, None);
    assert_eq!(market_lot.maximum_quantity, None);
    let min_notional = btc.notional_filters()[0];
    assert_eq!(min_notional.kind, BinanceNotionalFilterKind::MinNotional);
    assert_eq!(btc.notional_asset().as_str(), "USDT");
    assert_eq!(min_notional.minimum.unwrap().to_string(), "5.00000000");
    assert!(min_notional.minimum_applies_to_market);
    assert_eq!(min_notional.maximum, None);

    let eth = &response.symbols()[1];
    assert_eq!(eth.status(), TradingStatus::Suspended);
    let notional = eth.notional_filters()[0];
    assert_eq!(notional.kind, BinanceNotionalFilterKind::Notional);
    assert_eq!(notional.minimum.unwrap().to_string(), "0.00010000");
    assert_eq!(notional.maximum.unwrap().to_string(), "100.00000000");
    assert!(!notional.minimum_applies_to_market);
    assert!(!notional.maximum_applies_to_market);
}

#[test]
fn unknown_status_is_preserved_and_never_assumed_tradable() {
    let json = FIXTURE.replace("TRADING", "FUTURE_PROVIDER_STATE");
    let response = BinanceSpotExchangeInfo::parse(&json).unwrap();
    let symbol = &response.symbols()[0];
    assert_eq!(symbol.provider_status(), "FUTURE_PROVIDER_STATE");
    assert_eq!(symbol.status(), TradingStatus::Unknown);
}

#[test]
fn disabled_spot_permission_forces_conservative_suspended_status() {
    let json = FIXTURE.replace(
        "\"isSpotTradingAllowed\": true",
        "\"isSpotTradingAllowed\": false",
    );
    let response = BinanceSpotExchangeInfo::parse(&json).unwrap();
    assert_eq!(response.symbols()[0].status(), TradingStatus::Suspended);
}

#[test]
fn accepts_missing_optional_filters_and_rejects_duplicate_symbols() {
    let without_price = FIXTURE.replace(
        "{ \"filterType\": \"PRICE_FILTER\", \"minPrice\": \"0.00000000\", \"maxPrice\": \"1000000.00000000\", \"tickSize\": \"0.01000000\" },",
        "",
    );
    let without_rules = without_price.replace(
        "{ \"filterType\": \"LOT_SIZE\", \"minQty\": \"0.00001000\", \"maxQty\": \"9000.00000000\", \"stepSize\": \"0.00001000\" },",
        "",
    );
    let parsed = BinanceSpotExchangeInfo::parse(&without_rules).unwrap();
    let symbol = &parsed.symbols()[0];
    assert_eq!(symbol.price_filter(), None);
    assert_eq!(symbol.lot_size(), None);
    assert_eq!(symbol.price_increment(), None);
    assert_eq!(symbol.quantity_increment(), None);
    assert_eq!(symbol.minimum_quantity(), None);

    let duplicate = FIXTURE.replace(
        "\"symbols\": [",
        "\"symbols\": [\n    { \"symbol\": \"BTCUSDT\", \"status\": \"TRADING\", \"baseAsset\": \"BTC\", \"quoteAsset\": \"USDT\", \"isSpotTradingAllowed\": true, \"filters\": [ { \"filterType\": \"PRICE_FILTER\", \"minPrice\": \"0\", \"maxPrice\": \"0\", \"tickSize\": \"1\" }, { \"filterType\": \"LOT_SIZE\", \"minQty\": \"1\", \"maxQty\": \"1\", \"stepSize\": \"1\" } ] },"
    );
    assert!(matches!(
        BinanceSpotExchangeInfo::parse(&duplicate),
        Err(BinanceSpotParseError::DuplicateSymbol(symbol)) if symbol == "BTCUSDT"
    ));
}

#[test]
fn rejects_duplicate_filters_and_invalid_price_steps() {
    let filter = "{ \"filterType\": \"PRICE_FILTER\", \"minPrice\": \"0.00000000\", \"maxPrice\": \"1000000.00000000\", \"tickSize\": \"0.01000000\" },";
    let duplicate = FIXTURE.replace(filter, &format!("{filter}{filter}"));
    assert!(matches!(
        BinanceSpotExchangeInfo::parse(&duplicate),
        Err(BinanceSpotParseError::DuplicateFilter("PRICE_FILTER"))
    ));

    let invalid_tick = FIXTURE.replace(
        "\"tickSize\": \"0.01000000\"",
        "\"tickSize\": \"0.00000000\"",
    );
    assert!(matches!(
        BinanceSpotExchangeInfo::parse(&invalid_tick),
        Err(BinanceSpotParseError::InvalidValue {
            field: "tickSize",
            ..
        })
    ));
}

#[test]
fn ignores_unknown_future_filter_types_without_losing_known_constraints() {
    let json = FIXTURE.replace(
        "\"filters\": [",
        "\"filters\": [ { \"filterType\": \"FUTURE_FILTER\", \"opaque\": \"value\" },",
    );
    let response = BinanceSpotExchangeInfo::parse(&json).unwrap();
    assert_eq!(response.symbols().len(), 2);
    assert_eq!(
        response.symbols()[0]
            .price_increment()
            .unwrap()
            .value()
            .to_string(),
        "0.01000000"
    );
}
#[test]
fn maps_non_opening_statuses_to_suspended_and_keeps_end_of_day_unknown() {
    for status in [
        "HALT",
        "BREAK",
        "POST_TRADING",
        "AUCTION_MATCH",
        "CANCEL_ONLY",
    ] {
        let json = FIXTURE.replace("TRADING", status);
        let response = BinanceSpotExchangeInfo::parse(&json).unwrap();
        assert_eq!(
            response.symbols()[0].status(),
            TradingStatus::Suspended,
            "{status}"
        );
    }

    let json = FIXTURE.replace("TRADING", "END_OF_DAY");
    let response = BinanceSpotExchangeInfo::parse(&json).unwrap();
    assert_eq!(response.symbols()[0].status(), TradingStatus::Unknown);
}
