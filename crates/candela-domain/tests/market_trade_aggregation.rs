use std::time::Duration;

use candela_domain::{
    instrument::InstrumentId,
    market_calendar::{
        DstDisambiguation, LocalTime, MarketCalendar, SessionEndDay, SessionTemplate, TimeZoneId,
        TradingDate, TradingDays, Weekday,
    },
    market_data::{
        BarTime, MarketBarSeries, MarketTimestamp, MarketTrade, MarketTradeAggregationError,
        MarketTradeAggregator, MarketTradeSeries, OutOfSessionTradePolicy, Price, TradeSequence,
        Volume,
    },
    timeframe::{CalendarUnit, Timeframe},
};

fn time(hour: u8, minute: u8) -> LocalTime {
    LocalTime::new(hour, minute, 0).unwrap()
}

fn timestamp(value: &str) -> MarketTimestamp {
    value.parse().unwrap()
}

fn trade(at: &str, sequence: u64, price: &str, volume: &str) -> MarketTrade {
    MarketTrade::new(
        timestamp(at),
        TradeSequence::new(sequence),
        price.parse::<Price>().unwrap(),
        volume.parse::<Volume>().unwrap(),
    )
}

fn instrument() -> InstrumentId {
    InstrumentId::new("NASDAQ:AAPL").unwrap()
}

fn calendar(sessions: Vec<(Weekday, LocalTime, LocalTime, SessionEndDay)>) -> MarketCalendar {
    let timezone = TimeZoneId::new("Etc/UTC").unwrap();
    let templates = sessions.into_iter().map(|(day, start, end, end_day)| {
        SessionTemplate::new(
            timezone.clone(),
            TradingDays::new([day]).unwrap(),
            start,
            end,
            end_day,
            DstDisambiguation::Reject,
        )
        .unwrap()
    });
    MarketCalendar::new(templates).unwrap()
}

fn trade_series(trades: Vec<MarketTrade>) -> MarketTradeSeries {
    MarketTradeSeries::from_trades(instrument(), trades).unwrap()
}

#[test]
fn fixed_bars_align_to_each_session_start_and_keep_partial_final_bucket() {
    let market = calendar(vec![
        (
            Weekday::Monday,
            time(9, 30),
            time(11, 15),
            SessionEndDay::SameDay,
        ),
        (
            Weekday::Monday,
            time(13, 15),
            time(14, 0),
            SessionEndDay::SameDay,
        ),
    ]);
    let trades = trade_series(vec![
        trade("2024-06-17T09:30:00Z", 1, "100", "1"),
        trade("2024-06-17T10:29:59Z", 1, "101", "2"),
        trade("2024-06-17T10:30:00Z", 1, "99", "3"),
        trade("2024-06-17T11:14:59Z", 1, "102", "4"),
        trade("2024-06-17T13:15:00Z", 1, "103", "5"),
    ]);
    let timeframe = Timeframe::fixed(Duration::from_secs(60 * 60)).unwrap();

    let bars = MarketTradeAggregator::new(&market)
        .aggregate(&trades, timeframe)
        .unwrap();

    assert_eq!(bars.len(), 3);
    assert_eq!(
        bars.bars().iter().map(|bar| bar.time()).collect::<Vec<_>>(),
        [
            BarTime::UtcTimestamp(timestamp("2024-06-17T09:30:00Z")),
            BarTime::UtcTimestamp(timestamp("2024-06-17T10:30:00Z")),
            BarTime::UtcTimestamp(timestamp("2024-06-17T13:15:00Z")),
        ],
    );
    let first = bars.bars()[0].values();
    assert_eq!(first.ohlc().open().to_string(), "100");
    assert_eq!(first.ohlc().high().to_string(), "101");
    assert_eq!(first.ohlc().low().to_string(), "100");
    assert_eq!(first.ohlc().close().to_string(), "101");
    assert_eq!(first.volume().to_string(), "3");
    assert_eq!(bars.bars()[1].values().volume().to_string(), "7");
}

#[test]
fn calendar_day_bars_attribute_overnight_trades_to_session_start_date() {
    let market = calendar(vec![
        (
            Weekday::Monday,
            time(22, 0),
            time(2, 0),
            SessionEndDay::NextDay,
        ),
        (
            Weekday::Tuesday,
            time(9, 0),
            time(10, 0),
            SessionEndDay::SameDay,
        ),
    ]);
    let trades = trade_series(vec![
        trade("2024-06-18T01:00:00Z", 1, "10", "1"),
        trade("2024-06-18T09:30:00Z", 1, "11", "2"),
    ]);
    let bars = MarketTradeAggregator::new(&market)
        .aggregate(&trades, Timeframe::calendar(1, CalendarUnit::Day).unwrap())
        .unwrap();

    assert_eq!(bars.len(), 2);
    assert_eq!(
        bars.bars()[0].time(),
        BarTime::TradingDate(TradingDate::new(2024, 6, 17).unwrap())
    );
    assert_eq!(
        bars.bars()[1].time(),
        BarTime::TradingDate(TradingDate::new(2024, 6, 18).unwrap())
    );
}

#[test]
fn calendar_week_groups_multiple_sessions_into_one_aligned_bar() {
    let market = calendar(vec![
        (
            Weekday::Monday,
            time(9, 0),
            time(10, 0),
            SessionEndDay::SameDay,
        ),
        (
            Weekday::Tuesday,
            time(9, 0),
            time(10, 0),
            SessionEndDay::SameDay,
        ),
    ]);
    let trades = trade_series(vec![
        trade("2024-06-17T09:15:00Z", 1, "10", "1"),
        trade("2024-06-18T09:15:00Z", 1, "12", "2"),
    ]);
    let bars = MarketTradeAggregator::new(&market)
        .aggregate(&trades, Timeframe::calendar(1, CalendarUnit::Week).unwrap())
        .unwrap();

    assert_eq!(bars.len(), 1);
    assert_eq!(
        bars.bars()[0].time(),
        BarTime::TradingDate(TradingDate::new(2024, 6, 17).unwrap())
    );
    assert_eq!(bars.bars()[0].values().ohlc().open().to_string(), "10");
    assert_eq!(bars.bars()[0].values().ohlc().close().to_string(), "12");
    assert_eq!(bars.bars()[0].values().volume().to_string(), "3");
}

#[test]
fn equal_timestamp_trades_use_sequence_for_open_and_close() {
    let market = calendar(vec![(
        Weekday::Monday,
        time(9, 0),
        time(10, 0),
        SessionEndDay::SameDay,
    )]);
    let trades = trade_series(vec![
        trade("2024-06-17T09:15:00Z", 1, "10", "1"),
        trade("2024-06-17T09:15:00Z", 2, "12", "1"),
        trade("2024-06-17T09:15:00Z", 3, "11", "1"),
    ]);
    let bars = MarketTradeAggregator::new(&market)
        .aggregate(&trades, Timeframe::fixed(Duration::from_secs(60)).unwrap())
        .unwrap();

    assert_eq!(bars.bars()[0].values().ohlc().open().to_string(), "10");
    assert_eq!(bars.bars()[0].values().ohlc().close().to_string(), "11");
}

#[test]
fn rejects_out_of_session_trades_by_default() {
    let market = calendar(vec![(
        Weekday::Monday,
        time(9, 0),
        time(10, 0),
        SessionEndDay::SameDay,
    )]);
    let trades = trade_series(vec![trade("2024-06-17T10:00:00Z", 1, "10", "1")]);

    assert!(matches!(
        MarketTradeAggregator::new(&market)
            .aggregate(&trades, Timeframe::fixed(Duration::from_secs(60)).unwrap(),),
        Err(MarketTradeAggregationError::OutOfSessionTrade { trade_index: 0, .. })
    ));
}

#[test]
fn ignores_out_of_session_trades_only_when_explicitly_requested() {
    let market = calendar(vec![(
        Weekday::Monday,
        time(9, 0),
        time(10, 0),
        SessionEndDay::SameDay,
    )]);
    let trades = trade_series(vec![
        trade("2024-06-17T08:00:00Z", 1, "8", "1"),
        trade("2024-06-17T09:15:00Z", 1, "10", "2"),
    ]);
    let bars = MarketTradeAggregator::new(&market)
        .aggregate_with_policy(
            &trades,
            Timeframe::fixed(Duration::from_secs(60)).unwrap(),
            OutOfSessionTradePolicy::Ignore,
        )
        .unwrap();

    assert_eq!(bars.len(), 1);
    assert_eq!(bars.bars()[0].values().volume().to_string(), "2");
}

#[test]
fn reports_exact_volume_overflow_instead_of_rounding_or_wrapping() {
    let market = calendar(vec![(
        Weekday::Monday,
        time(9, 0),
        time(10, 0),
        SessionEndDay::SameDay,
    )]);
    let maximum = "79228162514264337593543950335";
    let trades = trade_series(vec![
        trade("2024-06-17T09:15:00Z", 1, "10", maximum),
        trade("2024-06-17T09:15:01Z", 1, "10", "1"),
    ]);

    assert_eq!(
        MarketTradeAggregator::new(&market)
            .aggregate(&trades, Timeframe::fixed(Duration::from_secs(60)).unwrap(),),
        Err(MarketTradeAggregationError::VolumeOverflow { trade_index: 1 })
    );
}

#[test]
fn empty_trade_series_produces_empty_bar_series_with_same_identity_and_timeframe() {
    let market = calendar(vec![(
        Weekday::Monday,
        time(9, 0),
        time(10, 0),
        SessionEndDay::SameDay,
    )]);
    let trades = trade_series(vec![]);
    let timeframe = Timeframe::calendar(1, CalendarUnit::Month).unwrap();

    let bars = MarketTradeAggregator::new(&market)
        .aggregate(&trades, timeframe)
        .unwrap();

    assert_eq!(bars, MarketBarSeries::new(instrument(), timeframe));
    assert!(bars.is_empty());
}

#[test]
fn fixed_buckets_follow_resolved_session_instants_across_dst_changes() {
    let timezone = TimeZoneId::new("America/New_York").unwrap();
    let session = SessionTemplate::new(
        timezone,
        TradingDays::new([Weekday::Monday]).unwrap(),
        time(9, 30),
        time(16, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let market = MarketCalendar::new([session]).unwrap();
    let trades = trade_series(vec![
        trade("2024-03-04T14:35:00Z", 1, "10", "1"),
        trade("2024-03-11T13:35:00Z", 1, "11", "1"),
    ]);

    let bars = MarketTradeAggregator::new(&market)
        .aggregate(
            &trades,
            Timeframe::fixed(Duration::from_secs(60 * 60)).unwrap(),
        )
        .unwrap();

    assert_eq!(bars.len(), 2);
    assert_eq!(
        bars.bars().iter().map(|bar| bar.time()).collect::<Vec<_>>(),
        [
            BarTime::UtcTimestamp(timestamp("2024-03-04T14:30:00Z")),
            BarTime::UtcTimestamp(timestamp("2024-03-11T13:30:00Z")),
        ],
    );
}
