use candela_domain::{
    instrument::InstrumentId,
    market_data::{
        MarketTimestamp, MarketTrade, MarketTradeSeries, MarketTradeSeriesError,
        MarketTradeUpdateOutcome, Price, TradeSequence, Volume,
    },
};

fn trade(timestamp: i128, sequence: u64, price: &str) -> MarketTrade {
    MarketTrade::new(
        MarketTimestamp::from_unix_nanoseconds(timestamp).unwrap(),
        TradeSequence::new(sequence),
        price.parse::<Price>().unwrap(),
        "0.25".parse::<Volume>().unwrap(),
    )
}

fn series() -> MarketTradeSeries {
    MarketTradeSeries::new(InstrumentId::new("NASDAQ:AAPL").unwrap())
}

#[test]
fn trade_sequence_disambiguates_equal_utc_timestamps() {
    let mut trades = series();
    trades.update_latest(trade(10, 2, "10")).unwrap();
    trades.update_latest(trade(10, 3, "11")).unwrap();

    assert_eq!(trades.len(), 2);
    assert_eq!(trades.trades()[0].sequence().value(), 2);
    assert_eq!(trades.trades()[1].sequence().value(), 3);
}

#[test]
fn trade_series_replaces_equal_keys_and_inserts_historical_events() {
    let mut trades = MarketTradeSeries::from_trades(
        InstrumentId::new("NASDAQ:AAPL").unwrap(),
        vec![trade(10, 1, "10"), trade(10, 3, "30")],
    )
    .unwrap();

    assert_eq!(
        trades.update_latest(trade(10, 3, "31")).unwrap(),
        MarketTradeUpdateOutcome::ReplacedLatest
    );
    assert_eq!(
        trades.update_historical(trade(10, 2, "20")).unwrap(),
        MarketTradeUpdateOutcome::InsertedHistorical
    );
    assert_eq!(
        trades
            .trades()
            .iter()
            .map(|trade| trade.price().to_string())
            .collect::<Vec<_>>(),
        ["10", "20", "31"]
    );
}

#[test]
fn trade_series_rejects_invalid_bulk_order_without_losing_existing_data() {
    let mut trades = MarketTradeSeries::from_trades(
        InstrumentId::new("NASDAQ:AAPL").unwrap(),
        vec![trade(10, 1, "10")],
    )
    .unwrap();

    assert_eq!(
        trades.replace_all(vec![trade(10, 2, "20"), trade(10, 1, "10")]),
        Err(MarketTradeSeriesError::NonIncreasingOrder),
    );
    assert_eq!(trades.len(), 1);
    assert_eq!(trades.latest().unwrap().price().to_string(), "10");
}
