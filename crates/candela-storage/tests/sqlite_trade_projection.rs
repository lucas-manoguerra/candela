mod common;

use candela_domain::market_data::{
    MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId, OutOfSessionTradePolicy, Price,
    TradeRevision, TradeSequence, Volume,
};
use candela_storage::{SqliteMarketTradeProjection, StorageError};
use common::*;
#[test]
fn reopens_and_replays_new_corrected_and_cancelled_events() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 1, "10.25", "2.5"),
        ))
        .unwrap();
    stored
        .apply(new_event(
            "trade-b",
            trade("2024-06-17T10:10:00Z", 2, "11.5", "3"),
        ))
        .unwrap();
    stored
        .apply(correction(
            "trade-a",
            2,
            trade("2024-06-17T10:20:00Z", 3, "12.75", "4.25"),
        ))
        .unwrap();
    stored
        .apply(MarketTradeEvent::Cancelled {
            trade_id: MarketTradeId::new("trade-b").unwrap(),
            revision: TradeRevision::new(2).unwrap(),
            source_identity: Some(source_identity("trade-b")),
        })
        .unwrap();
    let expected = stored.projection().clone();
    assert_eq!(stored.event_count().unwrap(), 4);
    assert_eq!(stored.event_history().unwrap().len(), 4);
    drop(stored);

    let recovered = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();

    assert_eq!(recovered.projection(), &expected);
    assert_eq!(recovered.projection().ledger().identity_count(), 2);
    assert_eq!(recovered.projection().ledger().active_count(), 1);
    assert_eq!(recovered.projection().bars().len(), 1);
    assert_eq!(recovered.event_count().unwrap(), 4);
    drop(recovered);
    remove_database(&path);
}

#[test]
fn exact_duplicate_replay_is_idempotent_across_storage_and_projection() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let event = new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2"));

    assert!(stored.apply(event.clone()).unwrap().changed());
    assert!(!stored.apply(event).unwrap().changed());
    assert_eq!(stored.event_count().unwrap(), 1);

    drop(stored);
    remove_database(&path);
}

#[test]
fn revision_conflict_does_not_append_or_change_projection() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 1, "10", "2"),
        ))
        .unwrap();
    let before = stored.projection().clone();

    let result = stored.apply(new_event(
        "trade-a",
        trade("2024-06-17T09:10:00Z", 1, "99", "2"),
    ));

    assert!(matches!(result, Err(StorageError::Projection(_))));
    assert_eq!(stored.projection(), &before);
    assert_eq!(stored.event_count().unwrap(), 1);
    drop(stored);
    remove_database(&path);
}

#[test]
fn aggregation_failure_is_rejected_before_durable_append() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let result = stored.apply(new_event(
        "outside-session",
        trade("2024-06-17T13:10:00Z", 1, "10", "2"),
    ));

    assert!(matches!(result, Err(StorageError::Projection(_))));
    assert_eq!(stored.projection().ledger().identity_count(), 0);
    assert_eq!(stored.event_count().unwrap(), 0);
    drop(stored);

    let recovered = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    assert_eq!(recovered.projection().ledger().identity_count(), 0);
    drop(recovered);
    remove_database(&path);
}

#[test]
fn one_database_keeps_instrument_histories_isolated() {
    let path = database_path();
    let mut a = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let mut b = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:MSFT")).unwrap();
    a.apply(new_event(
        "same-id",
        trade("2024-06-17T09:10:00Z", 1, "10", "2"),
    ))
    .unwrap();
    b.apply(new_event(
        "same-id",
        trade("2024-06-17T09:10:00Z", 1, "20", "3"),
    ))
    .unwrap();

    assert_eq!(a.event_count().unwrap(), 1);
    assert_eq!(b.event_count().unwrap(), 1);
    assert_eq!(
        a.projection().bars().bars()[0]
            .values()
            .ohlc()
            .open()
            .to_string(),
        "10"
    );
    assert_eq!(
        b.projection().bars().bars()[0]
            .values()
            .ohlc()
            .open()
            .to_string(),
        "20"
    );
    drop(a);
    drop(b);
    remove_database(&path);
}

#[test]
fn persists_full_unsigned_and_nanosecond_ranges_without_narrowing() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(
        &path,
        projection_with_policy("NASDAQ:AAPL", OutOfSessionTradePolicy::Ignore),
    )
    .unwrap();
    let timestamp = MarketTimestamp::from_unix_nanoseconds(i64::MAX as i128 + 1).unwrap();
    let trade = MarketTrade::new(
        timestamp,
        TradeSequence::new(u64::MAX),
        "-79228162514264337593543950335".parse::<Price>().unwrap(),
        "79228162514264337593543950335".parse::<Volume>().unwrap(),
    );
    let id = MarketTradeId::new("wide-values").unwrap();
    stored.apply(new_event("wide-values", trade)).unwrap();
    stored
        .apply(correction(
            "wide-values",
            u64::MAX,
            MarketTrade::new(
                timestamp,
                TradeSequence::new(u64::MAX),
                "-0.0000000000000000000000000001".parse().unwrap(),
                "0.0000000000000000000000000001".parse().unwrap(),
            ),
        ))
        .unwrap();
    drop(stored);

    let recovered = SqliteMarketTradeProjection::open(
        &path,
        projection_with_policy("NASDAQ:AAPL", OutOfSessionTradePolicy::Ignore),
    )
    .unwrap();
    let recovered_trade = recovered.projection().ledger().active_trade(&id).unwrap();

    assert_eq!(recovered_trade.timestamp(), timestamp);
    assert_eq!(recovered_trade.sequence().value(), u64::MAX);
    assert_eq!(
        recovered_trade.price().to_string(),
        "-0.0000000000000000000000000001"
    );
    assert_eq!(
        recovered_trade.volume().to_string(),
        "0.0000000000000000000000000001"
    );
    assert_eq!(
        recovered.projection().ledger().revision(&id).unwrap(),
        TradeRevision::new(u64::MAX).unwrap()
    );
    drop(recovered);
    remove_database(&path);
}
