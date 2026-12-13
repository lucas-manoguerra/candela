use candela_domain::{instrument::TradingStatus, market_data::MarketTimestamp};
use candela_ingestion::{
    BinanceUmContractKind, BinanceUmFuturesExchangeInfo, BinanceUmFuturesParseError,
};

const FIXTURE: &str = include_str!("fixtures/binance_um_futures_exchange_info.json");

#[test]
fn parses_usdm_perpetual_and_preserves_exact_market_constraints() {
    let response = BinanceUmFuturesExchangeInfo::parse(FIXTURE).unwrap();
    assert_eq!(response.symbols().len(), 3);

    let perpetual = &response.symbols()[0];
    assert_eq!(perpetual.symbol().as_str(), "BTCUSDT");
    assert_eq!(perpetual.pair().as_str(), "BTCUSDT");
    assert_eq!(perpetual.base_asset().as_str(), "BTC");
    assert_eq!(perpetual.quote_asset().as_str(), "USDT");
    assert_eq!(perpetual.margin_asset().as_str(), "USDT");
    assert_eq!(perpetual.provider_contract_type(), "PERPETUAL");
    assert_eq!(
        perpetual.contract_kind(),
        Some(&BinanceUmContractKind::Perpetual)
    );
    assert_eq!(perpetual.delivery_date(), None);
    assert_eq!(
        perpetual.onboard_date(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_569_398_400_000_000_000).unwrap())
    );
    assert_eq!(perpetual.status(), TradingStatus::Trading);
    assert_eq!(
        perpetual
            .price_filter()
            .unwrap()
            .tick_size
            .unwrap()
            .value()
            .to_string(),
        "0.1000"
    );
    assert_eq!(
        perpetual
            .lot_size()
            .unwrap()
            .step_size
            .unwrap()
            .value()
            .to_string(),
        "0.001"
    );
    assert_eq!(
        perpetual
            .market_lot_size()
            .unwrap()
            .maximum_quantity
            .unwrap()
            .to_string(),
        "100"
    );
    assert_eq!(perpetual.minimum_notional().unwrap().to_string(), "5");
    assert_eq!(perpetual.notional_asset().as_str(), "USDT");
}

#[test]
fn parses_dated_contract_expiry_and_pending_status() {
    let response = BinanceUmFuturesExchangeInfo::parse(FIXTURE).unwrap();
    let dated = &response.symbols()[1];
    let expiry = MarketTimestamp::from_unix_nanoseconds(1_743_148_800_000_000_000).unwrap();
    assert_eq!(dated.symbol().as_str(), "BTCUSDT_250328");
    assert_eq!(dated.pair().as_str(), "BTCUSDT");
    assert_eq!(
        dated.contract_kind(),
        Some(&BinanceUmContractKind::CurrentQuarter)
    );
    assert_eq!(dated.delivery_date(), Some(expiry));
    assert_eq!(dated.status(), TradingStatus::PreLaunch);
    assert_eq!(dated.price_filter().unwrap().minimum_price, None);
    assert_eq!(dated.price_filter().unwrap().maximum_price, None);
    assert_eq!(
        dated
            .price_filter()
            .unwrap()
            .tick_size
            .unwrap()
            .value()
            .to_string(),
        "0.1"
    );
}

#[test]
fn preserves_unknown_contract_and_status_values_without_guessing() {
    let response = BinanceUmFuturesExchangeInfo::parse(FIXTURE).unwrap();
    let unknown = &response.symbols()[2];
    assert_eq!(unknown.provider_contract_type(), "FUTURE_NEW_TYPE");
    assert_eq!(unknown.contract_kind(), None);
    assert_eq!(unknown.delivery_date(), None);
    assert_eq!(unknown.provider_status(), "FUTURE_STATUS");
    assert_eq!(unknown.status(), TradingStatus::Unknown);
    assert_eq!(unknown.price_filter(), None);
    assert_eq!(unknown.lot_size(), None);
}

#[test]
fn rejects_duplicate_symbols_and_duplicate_recognized_filters() {
    let duplicate_symbol = FIXTURE.replace(
        "\"symbols\": [",
        "\"symbols\": [ { \"symbol\": \"BTCUSDT\", \"pair\": \"BTCUSDT\", \"contractType\": \"PERPETUAL\", \"deliveryDate\": 0, \"status\": \"TRADING\", \"baseAsset\": \"BTC\", \"quoteAsset\": \"USDT\", \"marginAsset\": \"USDT\", \"filters\": [] },",
    );
    assert!(matches!(
        BinanceUmFuturesExchangeInfo::parse(&duplicate_symbol),
        Err(BinanceUmFuturesParseError::DuplicateSymbol(symbol)) if symbol == "BTCUSDT"
    ));

    let filter = "{ \"filterType\": \"PRICE_FILTER\", \"minPrice\": \"0.0100\", \"maxPrice\": \"1000000.0000\", \"tickSize\": \"0.1000\" },";
    let duplicate_filter = FIXTURE.replace(filter, &format!("{filter}{filter}"));
    assert!(matches!(
        BinanceUmFuturesExchangeInfo::parse(&duplicate_filter),
        Err(BinanceUmFuturesParseError::DuplicateFilter("PRICE_FILTER"))
    ));
}

#[test]
fn rejects_invalid_dated_expiry_and_negative_price_tick() {
    let invalid_expiry = FIXTURE.replace("\"deliveryDate\": 1743148800000", "\"deliveryDate\": 0");
    assert!(matches!(
        BinanceUmFuturesExchangeInfo::parse(&invalid_expiry),
        Err(BinanceUmFuturesParseError::InvalidValue {
            field: "deliveryDate",
            ..
        })
    ));

    let invalid_tick = FIXTURE.replace("\"tickSize\": \"0.1000\"", "\"tickSize\": \"-0.1\"");
    assert!(matches!(
        BinanceUmFuturesExchangeInfo::parse(&invalid_tick),
        Err(BinanceUmFuturesParseError::InvalidValue {
            field: "tickSize",
            ..
        })
    ));
}

#[test]
fn requires_margin_asset_and_preserves_distinct_contract_symbols_for_same_pair() {
    let response = BinanceUmFuturesExchangeInfo::parse(FIXTURE).unwrap();
    assert_ne!(
        response.symbols()[0].symbol(),
        response.symbols()[1].symbol()
    );
    assert_eq!(response.symbols()[0].pair(), response.symbols()[1].pair());

    let missing_margin_asset = FIXTURE.replace("\"marginAsset\": \"USDT\",", "");
    assert!(matches!(
        BinanceUmFuturesExchangeInfo::parse(&missing_margin_asset),
        Err(BinanceUmFuturesParseError::MissingField("marginAsset"))
    ));
}

#[test]
fn zero_price_tick_is_preserved_as_a_disabled_rule() {
    let json = FIXTURE.replace("\"tickSize\": \"0.1000\"", "\"tickSize\": \"0\"");
    let response = BinanceUmFuturesExchangeInfo::parse(&json).unwrap();
    assert_eq!(
        response.symbols()[0].price_filter().unwrap().tick_size,
        None
    );
}

#[test]
fn recognizes_all_documented_usdm_contract_types() {
    let cases = [
        ("CURRENT_MONTH", BinanceUmContractKind::CurrentMonth),
        ("NEXT_MONTH", BinanceUmContractKind::NextMonth),
        ("CURRENT_QUARTER", BinanceUmContractKind::CurrentQuarter),
        ("NEXT_QUARTER", BinanceUmContractKind::NextQuarter),
        (
            "PERPETUAL_DELIVERING",
            BinanceUmContractKind::PerpetualDelivering,
        ),
    ];
    for (raw, expected) in cases {
        let json = FIXTURE
            .replace(
                "\"contractType\": \"PERPETUAL\"",
                &format!("\"contractType\": \"{raw}\""),
            )
            .replace(
                "\"deliveryDate\": 4133404800000",
                "\"deliveryDate\": 1743148800000",
            );
        let response = BinanceUmFuturesExchangeInfo::parse(&json).unwrap();
        assert_eq!(
            response.symbols()[0].contract_kind(),
            Some(&expected),
            "{raw}"
        );
    }
}

#[test]
fn maps_documented_contract_statuses_conservatively() {
    for (raw, expected) in [
        ("TRADING", TradingStatus::Trading),
        ("PENDING_TRADING", TradingStatus::PreLaunch),
        ("PRE_DELIVERING", TradingStatus::Suspended),
        ("DELIVERING", TradingStatus::Suspended),
        ("PRE_SETTLE", TradingStatus::Suspended),
        ("SETTLING", TradingStatus::Suspended),
        ("DELIVERED", TradingStatus::Delisted),
        ("CLOSE", TradingStatus::Delisted),
        ("UNRECOGNIZED", TradingStatus::Unknown),
    ] {
        let json = FIXTURE.replace("\"status\": \"TRADING\"", &format!("\"status\": \"{raw}\""));
        let response = BinanceUmFuturesExchangeInfo::parse(&json).unwrap();
        assert_eq!(response.symbols()[0].status(), expected, "{raw}");
    }
}

#[test]
fn rejects_negative_provider_timestamps_and_invalid_pair_symbols() {
    let negative_onboard = FIXTURE.replace("\"onboardDate\": 1569398400000", "\"onboardDate\": -1");
    assert!(matches!(
        BinanceUmFuturesExchangeInfo::parse(&negative_onboard),
        Err(BinanceUmFuturesParseError::InvalidValue {
            field: "onboardDate",
            ..
        })
    ));

    let invalid_pair = FIXTURE.replace("\"pair\": \"BTCUSDT\"", "\"pair\": \" BTCUSDT \"");
    assert!(matches!(
        BinanceUmFuturesExchangeInfo::parse(&invalid_pair),
        Err(BinanceUmFuturesParseError::InvalidValue { field: "pair", .. })
    ));
}
