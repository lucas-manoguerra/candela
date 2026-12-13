use std::time::Duration;

use candela_domain::{
    instrument::InstrumentId,
    market_calendar::{
        DstDisambiguation, LocalTime, MarketCalendar, SessionEndDay, SessionTemplate, TimeZoneId,
        TradingDays, Weekday,
    },
    market_data::{
        MarketTimestamp, MarketTrade, MarketTradeAggregator, MarketTradeSeries,
        MarketTradeStreamAggregationError, MarketTradeStreamAggregator, OutOfSessionTradePolicy,
        Price, TradeSequence, Volume,
    },
    timeframe::{FixedInterval, Timeframe},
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

fn calendar(start: LocalTime, end: LocalTime) -> MarketCalendar {
    let timezone = TimeZoneId::new("Etc/UTC").unwrap();
    let session = SessionTemplate::new(
        timezone,
        TradingDays::new([Weekday::Monday]).unwrap(),
        start,
        end,
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    MarketCalendar::new([session]).unwrap()
}

fn aggregator(calendar: &MarketCalendar) -> MarketTradeStreamAggregator<'_> {
    MarketTradeStreamAggregator::new(
        calendar,
        instrument(),
        FixedInterval::new(Duration::from_secs(60 * 60)).unwrap(),
        OutOfSessionTradePolicy::Reject,
    )
}

#[test]
fn updates_open_bar_and_finalizes_it_at_the_watermark_boundary() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = aggregator(&market);

    let first = stream
        .push_trade(trade("2024-06-17T09:10:00Z", 1, "10", "2"))
        .unwrap();
    assert_eq!(first.finalized(), None);
    assert_eq!(
        first.current().unwrap().values().ohlc().open().to_string(),
        "10"
    );

    let second = stream
        .push_trade(trade("2024-06-17T09:20:00Z", 1, "12", "3"))
        .unwrap();
    let snapshot = second.current().unwrap();
    assert_eq!(snapshot.values().ohlc().high().to_string(), "12");
    assert_eq!(snapshot.values().ohlc().close().to_string(), "12");
    assert_eq!(snapshot.values().volume().to_string(), "5");

    assert_eq!(
        stream
            .advance_watermark(timestamp("2024-06-17T09:59:59Z"))
            .unwrap(),
        None
    );
    let finalized = stream
        .advance_watermark(timestamp("2024-06-17T10:00:00Z"))
        .unwrap()
        .unwrap();
    assert_eq!(finalized, snapshot);
    assert_eq!(stream.current_bar().unwrap(), None);
}

#[test]
fn moving_to_next_bucket_finalizes_previous_and_matches_batch_output() {
    let market = calendar(time(9, 0), time(12, 0));
    let first = trade("2024-06-17T09:10:00Z", 1, "10", "2");
    let second = trade("2024-06-17T09:20:00Z", 1, "12", "3");
    let third = trade("2024-06-17T10:10:00Z", 1, "11", "4");
    let mut stream = aggregator(&market);

    stream.push_trade(first).unwrap();
    stream.push_trade(second).unwrap();
    let transition = stream.push_trade(third).unwrap();
    let first_final = transition.finalized().unwrap();
    let second_final = stream.finish().unwrap().unwrap();

    let trades = MarketTradeSeries::from_trades(instrument(), vec![first, second, third]).unwrap();
    let batch = MarketTradeAggregator::new(&market)
        .aggregate(
            &trades,
            Timeframe::fixed(Duration::from_secs(60 * 60)).unwrap(),
        )
        .unwrap();
    assert_eq!(batch.bars(), [first_final, second_final]);
}

#[test]
fn equal_timestamps_are_ordered_by_sequence_and_duplicate_keys_are_rejected() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = aggregator(&market);
    stream
        .push_trade(trade("2024-06-17T09:10:00Z", 1, "10", "1"))
        .unwrap();
    let update = stream
        .push_trade(trade("2024-06-17T09:10:00Z", 2, "12", "1"))
        .unwrap();
    assert_eq!(
        update
            .current()
            .unwrap()
            .values()
            .ohlc()
            .close()
            .to_string(),
        "12"
    );

    assert!(matches!(
        stream.push_trade(trade("2024-06-17T09:10:00Z", 2, "13", "1")),
        Err(MarketTradeStreamAggregationError::OutOfOrderTrade { .. })
    ));
}

#[test]
fn rejects_late_trades_without_mutating_the_open_bar() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = aggregator(&market);
    stream
        .push_trade(trade("2024-06-17T09:10:00Z", 1, "10", "2"))
        .unwrap();
    stream
        .advance_watermark(timestamp("2024-06-17T09:15:00Z"))
        .unwrap();

    assert!(matches!(
        stream.push_trade(trade("2024-06-17T09:14:59Z", 1, "99", "100")),
        Err(MarketTradeStreamAggregationError::LateTrade { .. })
    ));
    assert_eq!(
        stream
            .current_bar()
            .unwrap()
            .unwrap()
            .values()
            .ohlc()
            .close()
            .to_string(),
        "10"
    );
    let at_watermark = stream
        .push_trade(trade("2024-06-17T09:15:00Z", 1, "11", "1"))
        .unwrap();
    assert_eq!(
        at_watermark
            .current()
            .unwrap()
            .values()
            .ohlc()
            .close()
            .to_string(),
        "11"
    );
}

#[test]
fn watermark_cannot_move_backwards_and_equal_watermarks_are_idempotent() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = aggregator(&market);
    let first = timestamp("2024-06-17T09:00:00Z");
    stream.advance_watermark(first).unwrap();
    stream.advance_watermark(first).unwrap();

    assert_eq!(
        stream.advance_watermark(timestamp("2024-06-17T08:59:59Z")),
        Err(MarketTradeStreamAggregationError::WatermarkRegression {
            previous: first,
            next: timestamp("2024-06-17T08:59:59Z"),
        })
    );
}

#[test]
fn finalizes_partial_bucket_at_the_resolved_session_end() {
    let market = calendar(time(9, 30), time(10, 15));
    let mut stream = aggregator(&market);
    stream
        .push_trade(trade("2024-06-17T10:14:59Z", 1, "10", "1"))
        .unwrap();

    let bar = stream
        .advance_watermark(timestamp("2024-06-17T10:15:00Z"))
        .unwrap()
        .unwrap();
    assert_eq!(
        bar.time(),
        candela_domain::market_data::BarTime::UtcTimestamp(timestamp("2024-06-17T09:30:00Z"))
    );
}

#[test]
fn out_of_session_ignore_advances_order_key_without_emitting_a_bar() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = MarketTradeStreamAggregator::new(
        &market,
        instrument(),
        FixedInterval::new(Duration::from_secs(60)).unwrap(),
        OutOfSessionTradePolicy::Ignore,
    );
    let ignored = stream
        .push_trade(trade("2024-06-17T08:45:00Z", 1, "10", "1"))
        .unwrap();
    assert!(ignored.was_ignored());
    assert_eq!(ignored.finalized(), None);
    assert_eq!(ignored.current(), None);

    assert!(matches!(
        stream.push_trade(trade("2024-06-17T08:44:59Z", 1, "10", "1")),
        Err(MarketTradeStreamAggregationError::OutOfOrderTrade { .. })
    ));
    assert!(
        stream
            .push_trade(trade("2024-06-17T09:10:00Z", 1, "11", "1"))
            .unwrap()
            .current()
            .is_some()
    );
}

#[test]
fn volume_overflow_does_not_mutate_state_or_consume_the_failed_order_key() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = aggregator(&market);
    let maximum = "79228162514264337593543950335";
    stream
        .push_trade(trade("2024-06-17T09:10:00Z", 1, "10", maximum))
        .unwrap();

    let overflow = trade("2024-06-17T09:10:01Z", 2, "99", "1");
    assert!(matches!(
        stream.push_trade(overflow),
        Err(MarketTradeStreamAggregationError::VolumeOverflow { .. })
    ));
    assert_eq!(
        stream
            .current_bar()
            .unwrap()
            .unwrap()
            .values()
            .ohlc()
            .close()
            .to_string(),
        "10"
    );

    let retry = trade("2024-06-17T09:10:01Z", 2, "11", "0");
    let update = stream.push_trade(retry).unwrap();
    assert_eq!(
        update
            .current()
            .unwrap()
            .values()
            .ohlc()
            .close()
            .to_string(),
        "11"
    );
}

#[test]
fn finish_emits_the_open_bar_and_empty_stream_finishes_without_a_bar() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = aggregator(&market);
    stream
        .push_trade(trade("2024-06-17T09:10:00Z", 1, "10", "1"))
        .unwrap();
    assert!(stream.finish().unwrap().is_some());

    let empty = aggregator(&market);
    assert_eq!(empty.finish().unwrap(), None);
}

#[test]
fn default_out_of_session_policy_rejects_without_advancing_stream_order() {
    let market = calendar(time(9, 0), time(12, 0));
    let mut stream = aggregator(&market);
    assert!(matches!(
        stream.push_trade(trade("2024-06-17T08:00:00Z", 1, "10", "1")),
        Err(MarketTradeStreamAggregationError::OutOfSessionTrade { .. })
    ));
    assert!(
        stream
            .push_trade(trade("2024-06-17T09:10:00Z", 1, "10", "1"))
            .unwrap()
            .current()
            .is_some()
    );
}

#[test]
fn a_new_session_finalizes_the_previous_session_bucket_without_filling_the_break() {
    let timezone = TimeZoneId::new("Etc/UTC").unwrap();
    let sessions = [(time(9, 0), time(10, 0)), (time(11, 0), time(12, 0))]
        .into_iter()
        .map(|(start, end)| {
            SessionTemplate::new(
                timezone.clone(),
                TradingDays::new([Weekday::Monday]).unwrap(),
                start,
                end,
                SessionEndDay::SameDay,
                DstDisambiguation::Reject,
            )
            .unwrap()
        });
    let market = MarketCalendar::new(sessions).unwrap();
    let mut stream = aggregator(&market);
    stream
        .push_trade(trade("2024-06-17T09:30:00Z", 1, "10", "1"))
        .unwrap();
    let transition = stream
        .push_trade(trade("2024-06-17T11:30:00Z", 1, "12", "1"))
        .unwrap();

    assert_eq!(
        transition.finalized().unwrap().time(),
        candela_domain::market_data::BarTime::UtcTimestamp(timestamp("2024-06-17T09:00:00Z"))
    );
    assert_eq!(
        transition.current().unwrap().time(),
        candela_domain::market_data::BarTime::UtcTimestamp(timestamp("2024-06-17T11:00:00Z"))
    );
    assert!(stream.finish().unwrap().is_some());
}

#[test]
fn fixed_stream_buckets_follow_resolved_session_instants_across_dst() {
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
    let mut stream = aggregator(&market);
    stream
        .push_trade(trade("2024-03-04T14:35:00Z", 1, "10", "1"))
        .unwrap();
    let transition = stream
        .push_trade(trade("2024-03-11T13:35:00Z", 1, "11", "1"))
        .unwrap();

    assert_eq!(
        transition.finalized().unwrap().time(),
        candela_domain::market_data::BarTime::UtcTimestamp(timestamp("2024-03-04T14:30:00Z"))
    );
    assert_eq!(
        transition.current().unwrap().time(),
        candela_domain::market_data::BarTime::UtcTimestamp(timestamp("2024-03-11T13:30:00Z"))
    );
}
