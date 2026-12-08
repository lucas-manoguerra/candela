use candela_domain::market_calendar::TradingDate;
use candela_domain::market_data::{
    BarTime, BarTimeDomain, MarketBar, MarketTimestamp, Ohlc, OhlcError, Ohlcv, Price, Volume,
    VolumeError,
};

fn price(value: &str) -> Price {
    value.parse().unwrap()
}

#[test]
fn public_price_api_preserves_exact_decimal_text_and_scaled_values() {
    let parsed: Price = "123456789.000000000000000001".parse().unwrap();
    let scaled = Price::from_scaled(123_456_789_000_000_000_000_000_001, 18).unwrap();

    assert_eq!(parsed, scaled);
    assert_eq!(parsed.to_string(), "123456789.000000000000000001");
}

#[test]
fn public_volume_api_rejects_negative_values_and_checks_addition() {
    assert_eq!("-0.0001".parse::<Volume>(), Err(VolumeError::Negative));
    let first: Volume = "0.00000001".parse().unwrap();
    let second = Volume::from_scaled(2, 8).unwrap();

    assert_eq!(first.checked_add(second).unwrap().to_string(), "0.00000003");
}

#[test]
fn public_ohlc_api_validates_price_relationships_exactly() {
    let valid = Ohlc::new(
        price("-10.01"),
        price("-9.99"),
        price("-10.05"),
        price("-10.00"),
    )
    .unwrap();
    assert_eq!(valid.low().to_string(), "-10.05");

    assert_eq!(
        Ohlc::new(price("10"), price("9.99"), price("9"), price("10.5")),
        Err(OhlcError::InvalidPriceOrdering),
    );
}

#[test]
fn ohlcv_composes_price_and_volume_values() {
    let prices = Ohlc::new(
        price("100.01"),
        price("102.50"),
        price("99.95"),
        price("101.25"),
    )
    .unwrap();
    let volume: Volume = "1234.56780001".parse().unwrap();
    let bar = Ohlcv::new(prices, volume);

    assert_eq!(bar.ohlc().close().to_string(), "101.25");
    assert_eq!(bar.volume().to_string(), "1234.56780001");
}
#[test]
fn public_market_bar_api_keeps_timestamp_and_date_domains_distinct() {
    let timestamp: MarketTimestamp = "2024-06-19T15:22:45-04:00".parse().unwrap();
    let utc_time = BarTime::UtcTimestamp(timestamp);
    let date_time = BarTime::TradingDate(TradingDate::new(2024, 6, 19).unwrap());

    assert_eq!(utc_time.domain(), BarTimeDomain::UtcTimestamp);
    assert_eq!(date_time.domain(), BarTimeDomain::TradingDate);
    assert_eq!(utc_time.cmp_same_domain(date_time), None);

    let ohlc = Ohlc::new(price("10"), price("12"), price("9"), price("11")).unwrap();
    let bar = MarketBar::new(date_time, Ohlcv::new(ohlc, Volume::zero()));
    assert_eq!(bar.time(), date_time);
    assert_eq!(bar.values().ohlc().close().to_string(), "11");
}
