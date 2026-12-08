use std::time::Duration;

use candela_domain::{
    instrument::InstrumentId,
    market_calendar::{
        DstDisambiguation, LocalTime, MarketCalendar, SessionEndDay, SessionTemplate, TimeZoneId,
        TradingDays, Weekday,
    },
    market_data::{
        BarTime, MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId,
        MarketTradeLedgerDisposition, MarketTradeProjection, MarketTradeProjectionError,
        MarketTradeProjectionReplayError, OutOfSessionTradePolicy, Price, TradeRevision,
        TradeSequence, Volume,
    },
    timeframe::Timeframe,
};

fn calendar() -> MarketCalendar {
    let timezone = TimeZoneId::new("Etc/UTC").unwrap();
    let session = SessionTemplate::new(
        timezone,
        TradingDays::new([Weekday::Monday]).unwrap(),
        LocalTime::new(9, 0, 0).unwrap(),
        LocalTime::new(12, 0, 0).unwrap(),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    MarketCalendar::new([session]).unwrap()
}

fn projection(policy: OutOfSessionTradePolicy) -> MarketTradeProjection {
    MarketTradeProjection::new(
        InstrumentId::new("NASDAQ:AAPL").unwrap(),
        calendar(),
        Timeframe::fixed(Duration::from_secs(60 * 60)).unwrap(),
        policy,
    )
}

fn trade(at: &str, sequence: u64, price: &str, volume: &str) -> MarketTrade {
    MarketTrade::new(
        at.parse::<MarketTimestamp>().unwrap(),
        TradeSequence::new(sequence),
        price.parse::<Price>().unwrap(),
        volume.parse::<Volume>().unwrap(),
    )
}

fn new_event(id: &str, trade: MarketTrade) -> MarketTradeEvent {
    MarketTradeEvent::New {
        trade_id: MarketTradeId::new(id).unwrap(),
        revision: TradeRevision::new(1).unwrap(),
        source_identity: None,
        trade,
    }
}

fn correction(id: &str, revision: u64, trade: MarketTrade) -> MarketTradeEvent {
    MarketTradeEvent::Corrected {
        trade_id: MarketTradeId::new(id).unwrap(),
        revision: TradeRevision::new(revision).unwrap(),
        source_identity: None,
        trade,
    }
}

#[test]
fn new_trade_updates_ledger_and_materialized_bar_together() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    let update = view
        .apply(new_event("a", trade("2024-06-17T09:10:00Z", 1, "10", "2")))
        .unwrap();

    assert!(update.changed());
    assert_eq!(view.ledger().active_count(), 1);
    assert_eq!(view.bars().len(), 1);
    assert_eq!(view.bars().bars()[0].values().volume().to_string(), "2");
}

#[test]
fn correction_rebuilds_old_and_new_buckets_without_stale_contributions() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    let original = trade("2024-06-17T09:10:00Z", 1, "10", "2");
    let other = trade("2024-06-17T10:10:00Z", 2, "11", "3");
    view.apply(new_event("a", original)).unwrap();
    view.apply(new_event("b", other)).unwrap();

    view.apply(correction(
        "a",
        2,
        trade("2024-06-17T10:20:00Z", 3, "12", "5"),
    ))
    .unwrap();

    assert_eq!(view.bars().len(), 1);
    let bar = view.bars().bars()[0];
    assert_eq!(
        bar.time(),
        BarTime::UtcTimestamp("2024-06-17T10:00:00Z".parse().unwrap())
    );
    assert_eq!(bar.values().ohlc().open().to_string(), "11");
    assert_eq!(bar.values().ohlc().close().to_string(), "12");
    assert_eq!(bar.values().volume().to_string(), "8");
}

#[test]
fn cancellation_removes_trade_and_empty_bucket() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    view.apply(new_event("a", trade("2024-06-17T09:10:00Z", 1, "10", "2")))
        .unwrap();
    view.apply(new_event("b", trade("2024-06-17T10:10:00Z", 2, "11", "3")))
        .unwrap();

    view.apply(MarketTradeEvent::Cancelled {
        trade_id: MarketTradeId::new("a").unwrap(),
        revision: TradeRevision::new(2).unwrap(),
        source_identity: None,
    })
    .unwrap();

    assert_eq!(view.ledger().active_count(), 1);
    assert_eq!(view.bars().len(), 1);
    assert_eq!(view.bars().bars()[0].values().volume().to_string(), "3");
}

#[test]
fn aggregation_failure_rolls_back_ledger_and_bars() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    view.apply(new_event("a", trade("2024-06-17T09:10:00Z", 1, "10", "2")))
        .unwrap();
    let before = view.clone();

    let result = view.apply(new_event("b", trade("2024-06-17T13:10:00Z", 2, "11", "3")));

    assert!(matches!(
        result,
        Err(MarketTradeProjectionError::Aggregation(_))
    ));
    assert_eq!(view, before);
}

#[test]
fn exact_replay_is_idempotent_and_does_not_change_projection() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    let event = new_event("a", trade("2024-06-17T09:10:00Z", 1, "10", "2"));
    view.apply(event.clone()).unwrap();
    let before = view.clone();

    let replay = view.apply(event).unwrap();

    assert!(!replay.changed());
    assert_eq!(
        replay.ledger_update().disposition(),
        MarketTradeLedgerDisposition::Duplicate
    );
    assert_eq!(view, before);
}

#[test]
fn volume_overflow_rolls_back_both_published_views() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    view.apply(new_event(
        "a",
        trade(
            "2024-06-17T09:10:00Z",
            1,
            "10",
            "79228162514264337593543950335",
        ),
    ))
    .unwrap();
    let before = view.clone();

    let result = view.apply(new_event("b", trade("2024-06-17T09:10:01Z", 2, "11", "1")));

    assert!(matches!(
        result,
        Err(MarketTradeProjectionError::Aggregation(_))
    ));
    assert_eq!(view, before);
}

#[test]
fn ignore_policy_retains_out_of_session_trade_in_ledger_but_not_bars() {
    let mut view = projection(OutOfSessionTradePolicy::Ignore);

    let update = view
        .apply(new_event("a", trade("2024-06-17T13:10:00Z", 1, "10", "2")))
        .unwrap();

    assert!(update.changed());
    assert_eq!(view.ledger().active_count(), 1);
    assert!(view.bars().is_empty());
}

#[test]
fn batch_replay_matches_sequential_projection_and_rebuilds_bars_once() {
    let events = vec![
        new_event("a", trade("2024-06-17T09:10:00Z", 1, "10", "2")),
        new_event("b", trade("2024-06-17T10:10:00Z", 2, "11", "3")),
        correction("a", 2, trade("2024-06-17T10:20:00Z", 3, "12", "5")),
        MarketTradeEvent::Cancelled {
            trade_id: MarketTradeId::new("b").unwrap(),
            revision: TradeRevision::new(2).unwrap(),
            source_identity: None,
        },
    ];
    let mut sequential = projection(OutOfSessionTradePolicy::Reject);
    for event in events.iter().cloned() {
        sequential.apply(event).unwrap();
    }
    let mut replayed = projection(OutOfSessionTradePolicy::Reject);

    replayed.replay(events).unwrap();

    assert_eq!(replayed, sequential);
}

#[test]
fn batch_replay_aggregation_failure_preserves_both_published_views() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    view.apply(new_event(
        "existing",
        trade("2024-06-17T09:10:00Z", 1, "10", "2"),
    ))
    .unwrap();
    let before = view.clone();
    let events = vec![
        new_event("valid", trade("2024-06-17T10:10:00Z", 2, "11", "3")),
        new_event("outside", trade("2024-06-17T13:10:00Z", 3, "12", "4")),
    ];

    let result = view.replay(events);

    assert!(matches!(
        result,
        Err(MarketTradeProjectionReplayError::Aggregation(_))
    ));
    assert_eq!(view, before);
}

#[test]
fn batch_replay_reports_the_first_invalid_ledger_event_and_rolls_back() {
    let mut view = projection(OutOfSessionTradePolicy::Reject);
    let before = view.clone();
    let events = vec![
        new_event("a", trade("2024-06-17T09:10:00Z", 1, "10", "2")),
        new_event("b", trade("2024-06-17T09:10:00Z", 1, "11", "3")),
    ];

    let result = view.replay(events);

    assert!(matches!(
        result,
        Err(MarketTradeProjectionReplayError::Ledger(error)) if error.event_index() == 1
    ));
    assert_eq!(view, before);
}
