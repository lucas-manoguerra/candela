use crate::{
    instrument::InstrumentId,
    market_data::{
        MarketTimestamp, MarketTrade, MarketTradeSeries, MarketTradeSeriesError,
        MarketTradeUpdateOutcome, Price, TradeSequence, Volume,
    },
};

fn instrument_id() -> InstrumentId {
    InstrumentId::new("NASDAQ:AAPL").unwrap()
}

fn trade(timestamp: i128, sequence: u64, price: &str) -> MarketTrade {
    MarketTrade::new(
        MarketTimestamp::from_unix_nanoseconds(timestamp).unwrap(),
        TradeSequence::new(sequence),
        price.parse::<Price>().unwrap(),
        "1.25".parse::<Volume>().unwrap(),
    )
}

#[test]
fn orders_equal_timestamps_by_stable_trade_sequence() {
    let mut series = MarketTradeSeries::new(instrument_id());
    assert_eq!(
        series.update_latest(trade(10, 2, "10")).unwrap(),
        MarketTradeUpdateOutcome::Appended
    );
    assert_eq!(
        series.update_latest(trade(10, 3, "11")).unwrap(),
        MarketTradeUpdateOutcome::Appended
    );
    assert_eq!(
        series.update_latest(trade(11, 1, "12")).unwrap(),
        MarketTradeUpdateOutcome::Appended
    );

    let keys: Vec<_> = series
        .trades()
        .iter()
        .map(|trade| {
            (
                trade.timestamp().as_unix_nanoseconds(),
                trade.sequence().value(),
            )
        })
        .collect();
    assert_eq!(keys, [(10, 2), (10, 3), (11, 1)]);
}

#[test]
fn replaces_same_order_key_and_rejects_older_live_updates() {
    let mut series = MarketTradeSeries::from_trades(
        instrument_id(),
        vec![trade(10, 1, "10"), trade(10, 2, "11")],
    )
    .unwrap();

    assert_eq!(
        series.update_latest(trade(10, 2, "12")).unwrap(),
        MarketTradeUpdateOutcome::ReplacedLatest
    );
    assert_eq!(
        series.update_latest(trade(10, 1, "9")),
        Err(MarketTradeSeriesError::OutOfOrder)
    );
    assert_eq!(series.latest().unwrap().price().to_string(), "12");
}

#[test]
fn inserts_and_replaces_historical_trades_without_breaking_order() {
    let mut series = MarketTradeSeries::from_trades(
        instrument_id(),
        vec![trade(10, 1, "10"), trade(10, 3, "30"), trade(20, 1, "40")],
    )
    .unwrap();

    assert_eq!(
        series.update_historical(trade(10, 2, "20")).unwrap(),
        MarketTradeUpdateOutcome::InsertedHistorical
    );
    assert_eq!(
        series.update_historical(trade(10, 1, "11")).unwrap(),
        MarketTradeUpdateOutcome::ReplacedHistorical
    );
    assert_eq!(
        series.update_historical(trade(20, 1, "41")).unwrap(),
        MarketTradeUpdateOutcome::ReplacedLatest
    );
    assert_eq!(
        series
            .trades()
            .iter()
            .map(|trade| trade.price().to_string())
            .collect::<Vec<_>>(),
        ["11", "20", "30", "41"]
    );
}

#[test]
fn bulk_replacement_is_transactional_and_requires_unique_order_keys() {
    let mut series =
        MarketTradeSeries::from_trades(instrument_id(), vec![trade(10, 1, "10")]).unwrap();
    assert_eq!(
        series.replace_all(vec![trade(10, 2, "20"), trade(10, 1, "10")]),
        Err(MarketTradeSeriesError::NonIncreasingOrder),
    );
    assert_eq!(series.len(), 1);
    assert_eq!(series.latest().unwrap().price().to_string(), "10");
}

#[test]
fn clear_preserves_instrument_identity() {
    let mut series =
        MarketTradeSeries::from_trades(instrument_id(), vec![trade(10, 1, "10")]).unwrap();
    series.clear();
    assert!(series.is_empty());
    assert_eq!(series.instrument_id().as_str(), "NASDAQ:AAPL");
}
