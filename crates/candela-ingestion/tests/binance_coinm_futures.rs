use candela_domain::{instrument::TradingStatus, market_data::MarketTimestamp};
use candela_ingestion::{BinanceCoinmFuturesExchangeInfo, BinanceCoinmFuturesParseError};
const FIXTURE: &str = include_str!("fixtures/binance_coinm_futures_exchange_info.json");
#[test]
fn parses_contract_multiplier_and_contract_count_filters() {
    let x = BinanceCoinmFuturesExchangeInfo::parse(FIXTURE).unwrap();
    assert_eq!(x.symbols().len(), 2);
    let p = &x.symbols()[0];
    assert_eq!(p.symbol().as_str(), "BTCUSD_PERP");
    assert_eq!(p.pair().as_str(), "BTCUSD");
    assert_eq!(p.base_asset().as_str(), "BTC");
    assert_eq!(p.quote_asset().as_str(), "USD");
    assert_eq!(p.margin_asset().as_str(), "BTC");
    assert_eq!(p.contract_size().amount().to_string(), "100");
    assert_eq!(p.contract_size().asset().as_str(), "USD");
    assert_eq!(p.status(), TradingStatus::Trading);
    assert_eq!(p.delivery_date(), None);
    assert_eq!(
        p.lot_size().unwrap().minimum_quantity.value().to_string(),
        "1"
    );
    assert_eq!(
        p.lot_size().unwrap().step_size.unwrap().value().to_string(),
        "1"
    );
    assert_eq!(
        p.market_lot_size()
            .unwrap()
            .maximum_quantity
            .unwrap()
            .to_string(),
        "100000"
    );
}
#[test]
fn parses_dated_contract_and_disabled_zero_bounds() {
    let x = BinanceCoinmFuturesExchangeInfo::parse(FIXTURE).unwrap();
    let d = &x.symbols()[1];
    assert_eq!(
        d.delivery_date(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_601_020_800_000_000_000).unwrap())
    );
    assert_eq!(d.status(), TradingStatus::PreLaunch);
    assert_eq!(d.price_filter().unwrap().minimum_price, None);
    assert_eq!(d.price_filter().unwrap().maximum_price, None);
    assert_eq!(d.lot_size().unwrap().maximum_quantity, None);
}
#[test]
fn rejects_invalid_size_duplicate_symbol_and_filter() {
    let bad = FIXTURE.replace("\"contractSize\":100", "\"contractSize\":0");
    assert!(matches!(
        BinanceCoinmFuturesExchangeInfo::parse(&bad),
        Err(BinanceCoinmFuturesParseError::InvalidValue {
            field: "contractSize",
            ..
        })
    ));
    let dup=FIXTURE.replace("\"symbols\":[","\"symbols\":[{\"symbol\":\"BTCUSD_PERP\",\"pair\":\"BTCUSD\",\"contractType\":\"PERPETUAL\",\"deliveryDate\":0,\"onboardDate\":1,\"contractStatus\":\"TRADING\",\"contractSize\":100,\"quoteAsset\":\"USD\",\"baseAsset\":\"BTC\",\"marginAsset\":\"BTC\",\"filters\":[]},");
    assert!(matches!(
        BinanceCoinmFuturesExchangeInfo::parse(&dup),
        Err(BinanceCoinmFuturesParseError::DuplicateSymbol(_))
    ));
    let f = "{\"filterType\":\"PRICE_FILTER\",\"minPrice\":\"0.1\",\"maxPrice\":\"100000\",\"tickSize\":\"0.1\"},";
    let dupf = FIXTURE.replace(f, &format!("{f}{f}"));
    assert!(matches!(
        BinanceCoinmFuturesExchangeInfo::parse(&dupf),
        Err(BinanceCoinmFuturesParseError::DuplicateFilter(
            "PRICE_FILTER"
        ))
    ));
}
#[test]
fn preserves_unknown_provider_values() {
    let j = FIXTURE
        .replace(
            "\"contractType\":\"PERPETUAL\"",
            "\"contractType\":\"FUTURE_TYPE\"",
        )
        .replace(
            "\"contractStatus\":\"TRADING\"",
            "\"contractStatus\":\"NEW_STATUS\"",
        );
    let x = BinanceCoinmFuturesExchangeInfo::parse(&j).unwrap();
    assert_eq!(x.symbols()[0].contract_type(), "FUTURE_TYPE");
    assert_eq!(x.symbols()[0].provider_status(), "NEW_STATUS");
    assert_eq!(x.symbols()[0].status(), TradingStatus::Unknown);
}

#[test]
fn rejects_missing_dated_expiry_and_negative_quantity_bounds() {
    let missing_expiry = FIXTURE.replace("\"deliveryDate\":1601020800000", "\"deliveryDate\":0");
    assert!(matches!(
        BinanceCoinmFuturesExchangeInfo::parse(&missing_expiry),
        Err(BinanceCoinmFuturesParseError::InvalidValue {
            field: "deliveryDate",
            ..
        })
    ));
    let negative_minimum = FIXTURE.replace("\"minQty\":\"1\"", "\"minQty\":\"-1\"");
    assert!(matches!(
        BinanceCoinmFuturesExchangeInfo::parse(&negative_minimum),
        Err(BinanceCoinmFuturesParseError::InvalidValue {
            field: "minQty",
            ..
        })
    ));
}
