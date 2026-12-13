use crate::{
    instrument::InstrumentId,
    market_calendar::TradingDate,
    market_data::{BarTime, MarketTimestamp, Ohlc, Ohlcv, Price, Volume},
    timeframe::{CalendarUnit, Timeframe},
};

use super::*;

fn id() -> InstrumentId {
    InstrumentId::new("NASDAQ:AAPL").unwrap()
}

fn fixed_timeframe() -> Timeframe {
    Timeframe::fixed(std::time::Duration::from_secs(60)).unwrap()
}

fn calendar_timeframe() -> Timeframe {
    Timeframe::calendar(1, CalendarUnit::Day).unwrap()
}

fn bar(time: i128, close: &str) -> MarketBar {
    let price = |value: &str| value.parse::<Price>().unwrap();
    let close = price(close);
    let ohlc = Ohlc::new(close, close, close, close).unwrap();
    MarketBar::new(
        BarTime::UtcTimestamp(MarketTimestamp::from_unix_nanoseconds(time).unwrap()),
        Ohlcv::new(ohlc, Volume::zero()),
    )
}

fn date_bar(day: u8, close: &str) -> MarketBar {
    let price = close.parse::<Price>().unwrap();
    let ohlc = Ohlc::new(price, price, price, price).unwrap();
    MarketBar::new(
        BarTime::TradingDate(TradingDate::new(2024, 1, day).unwrap()),
        Ohlcv::new(ohlc, Volume::zero()),
    )
}

#[test]
fn timeframe_selects_the_required_time_domain() {
    let fixed = MarketBarSeries::new(id(), fixed_timeframe());
    let calendar = MarketBarSeries::new(id(), calendar_timeframe());

    assert_eq!(fixed.time_domain(), BarTimeDomain::UtcTimestamp);
    assert_eq!(calendar.time_domain(), BarTimeDomain::TradingDate);
}

#[test]
fn update_latest_appends_newer_bars_and_replaces_equal_latest() {
    let mut series = MarketBarSeries::new(id(), fixed_timeframe());
    assert_eq!(
        series.update_latest(bar(10, "10")).unwrap(),
        MarketBarUpdateOutcome::Appended
    );
    assert_eq!(
        series.update_latest(bar(10, "11")).unwrap(),
        MarketBarUpdateOutcome::ReplacedLatest
    );
    assert_eq!(
        series.update_latest(bar(20, "12")).unwrap(),
        MarketBarUpdateOutcome::Appended
    );

    assert_eq!(series.len(), 2);
    assert_eq!(
        series.latest().unwrap().values().ohlc().close().to_string(),
        "12"
    );
    assert_eq!(series.bars()[0].values().ohlc().close().to_string(), "11");
}

#[test]
fn update_latest_rejects_older_bars_without_mutating_series() {
    let mut series =
        MarketBarSeries::from_bars(id(), fixed_timeframe(), vec![bar(10, "10"), bar(20, "20")])
            .unwrap();
    assert_eq!(
        series.update_latest(bar(15, "15")),
        Err(MarketBarSeriesError::OutOfOrder)
    );
    assert_eq!(series.len(), 2);
    assert_eq!(
        series.latest().unwrap().values().ohlc().close().to_string(),
        "20"
    );
}

#[test]
fn update_historical_inserts_and_replaces_without_breaking_order() {
    let mut series =
        MarketBarSeries::from_bars(id(), fixed_timeframe(), vec![bar(10, "10"), bar(30, "30")])
            .unwrap();
    assert_eq!(
        series.update_historical(bar(20, "20")).unwrap(),
        MarketBarUpdateOutcome::InsertedHistorical
    );
    assert_eq!(
        series.update_historical(bar(10, "11")).unwrap(),
        MarketBarUpdateOutcome::ReplacedHistorical
    );
    assert_eq!(
        series.update_historical(bar(30, "31")).unwrap(),
        MarketBarUpdateOutcome::ReplacedLatest
    );
    assert_eq!(
        series.update_historical(bar(40, "40")).unwrap(),
        MarketBarUpdateOutcome::Appended
    );
    assert_eq!(
        series
            .bars()
            .iter()
            .map(|bar| bar.time())
            .collect::<Vec<_>>(),
        vec![
            bar(10, "10").time(),
            bar(20, "20").time(),
            bar(30, "30").time(),
            bar(40, "40").time()
        ]
    );
}

#[test]
fn replace_all_is_transactional_and_requires_strict_order() {
    let mut series =
        MarketBarSeries::from_bars(id(), fixed_timeframe(), vec![bar(10, "10")]).unwrap();
    assert_eq!(
        series.replace_all(vec![bar(30, "30"), bar(20, "20")]),
        Err(MarketBarSeriesError::NonIncreasingTime)
    );
    assert_eq!(series.len(), 1);
    assert_eq!(
        series.latest().unwrap().values().ohlc().close().to_string(),
        "10"
    );
    assert_eq!(
        series.replace_all(vec![bar(10, "10"), bar(10, "11")]),
        Err(MarketBarSeriesError::NonIncreasingTime)
    );
}

#[test]
fn rejects_time_domain_that_does_not_match_timeframe() {
    let mut fixed = MarketBarSeries::new(id(), fixed_timeframe());
    assert_eq!(
        fixed.update_latest(date_bar(1, "10")),
        Err(MarketBarSeriesError::WrongTimeDomain {
            expected: BarTimeDomain::UtcTimestamp,
            actual: BarTimeDomain::TradingDate,
        }),
    );
    let mut calendar = MarketBarSeries::new(id(), calendar_timeframe());
    assert_eq!(
        calendar.update_latest(bar(10, "10")),
        Err(MarketBarSeriesError::WrongTimeDomain {
            expected: BarTimeDomain::TradingDate,
            actual: BarTimeDomain::UtcTimestamp,
        }),
    );
}

#[test]
fn clear_preserves_series_identity_and_timeframe() {
    let mut series =
        MarketBarSeries::from_bars(id(), fixed_timeframe(), vec![bar(10, "10")]).unwrap();
    series.clear();
    assert!(series.is_empty());
    assert_eq!(series.instrument_id().as_str(), "NASDAQ:AAPL");
    assert_eq!(series.timeframe(), fixed_timeframe());
    assert_eq!(series.time_domain(), BarTimeDomain::UtcTimestamp);
}
