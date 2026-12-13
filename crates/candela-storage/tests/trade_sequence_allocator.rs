mod common;

use candela_domain::market_data::TradeSourceId;
use candela_domain::market_data::{MarketTimestamp, MarketTradeId, Price, TradeRevision, Volume};
use candela_storage::{
    NewTrade, ProviderMessageId, ProviderMessageKey, SqliteMarketTradeProjection, StorageError,
};
use common::*;
use rusqlite::Connection;

fn high_water_mark(path: &std::path::Path, instrument: &str) -> Option<String> {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT high_water_mark FROM instrument_trade_sequences WHERE instrument_id = ?1",
            [instrument],
            |row| row.get(0),
        )
        .ok()
}

#[test]
fn tracks_the_maximum_sequence_across_new_and_corrected_events() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 7, "10", "2"),
        ))
        .unwrap();
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("7"));

    stored
        .apply(correction(
            "trade-a",
            2,
            trade("2024-06-17T09:11:00Z", 12, "11", "2"),
        ))
        .unwrap();
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("12"));
    drop(stored);
    remove_database(&path);
}

#[test]
fn tracks_provider_sequences_and_keeps_instruments_independent() {
    let path = database_path();
    let mut aapl = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let key = ProviderMessageKey::new(
        TradeSourceId::new("feed-primary").unwrap(),
        ProviderMessageId::new("message-1").unwrap(),
    );
    aapl.apply_ingested(
        key,
        new_event("trade-a", trade("2024-06-17T09:10:00Z", 99, "10", "2")),
    )
    .unwrap();
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("99"));

    let mut msft = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:MSFT")).unwrap();
    msft.apply(new_event(
        "trade-b",
        trade("2024-06-17T09:10:00Z", 3, "10", "2"),
    ))
    .unwrap();
    assert_eq!(high_water_mark(&path, "NASDAQ:MSFT").as_deref(), Some("3"));
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("99"));
    drop(msft);
    drop(aapl);
    remove_database(&path);
}

#[test]
fn sequence_state_is_unchanged_when_event_append_fails() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 5, "10", "2"),
        ))
        .unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER reject_sequence_test BEFORE INSERT ON market_trade_events
         WHEN NEW.trade_id = 'trade-b'
         BEGIN SELECT RAISE(ABORT, 'simulated append failure'); END;",
        )
        .unwrap();
    drop(connection);

    let result = stored.apply(new_event(
        "trade-b",
        trade("2024-06-17T09:11:00Z", 50, "11", "2"),
    ));
    assert!(matches!(result, Err(StorageError::Sqlite(_))));
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("5"));
    drop(stored);
    remove_database(&path);
}

#[test]
fn migration_from_schema_two_rebuilds_sequence_state_from_the_journal() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 42, "10", "2"),
        ))
        .unwrap();
    drop(stored);

    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("DROP TABLE instrument_trade_sequences; PRAGMA user_version = 2;")
        .unwrap();
    drop(connection);

    let recovered = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("42"));
    assert_eq!(recovered.event_count().unwrap(), 1);
    drop(recovered);
    remove_database(&path);
}

#[test]
fn recovery_rejects_sequence_state_that_does_not_match_the_journal() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 42, "10", "2"),
        ))
        .unwrap();
    drop(stored);

    let connection = Connection::open(&path).unwrap();
    connection.execute(
        "UPDATE instrument_trade_sequences SET high_water_mark = '41' WHERE instrument_id = 'NASDAQ:AAPL'",
        [],
    ).unwrap();
    drop(connection);

    let result = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL"));
    assert!(matches!(
        result,
        Err(StorageError::TradeSequenceStateMismatch { .. })
    ));
    remove_database(&path);
}

#[test]
fn fallback_allocator_assigns_the_next_sequence_and_recovers_it() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let update = stored
        .apply_new_trade(NewTrade::new(
            MarketTradeId::new("trade-a").unwrap(),
            TradeRevision::new(1).unwrap(),
            None,
            "2024-06-17T09:10:00Z".parse::<MarketTimestamp>().unwrap(),
            "10".parse::<Price>().unwrap(),
            "2".parse::<Volume>().unwrap(),
        ))
        .unwrap();
    assert_eq!(
        update
            .ledger_update()
            .current_trade()
            .unwrap()
            .sequence()
            .value(),
        1
    );
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("1"));
    drop(stored);

    let mut recovered =
        SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let next = recovered
        .apply_new_trade(NewTrade::new(
            MarketTradeId::new("trade-b").unwrap(),
            TradeRevision::new(1).unwrap(),
            None,
            "2024-06-17T09:11:00Z".parse::<MarketTimestamp>().unwrap(),
            "11".parse::<Price>().unwrap(),
            "3".parse::<Volume>().unwrap(),
        ))
        .unwrap();
    assert_eq!(
        next.ledger_update()
            .current_trade()
            .unwrap()
            .sequence()
            .value(),
        2
    );
    drop(recovered);
    remove_database(&path);
}

#[test]
fn provider_fallback_allocation_commits_message_event_and_sequence_together() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER reject_provider_message BEFORE INSERT ON provider_messages
         BEGIN SELECT RAISE(ABORT, 'simulated inbox failure'); END;",
        )
        .unwrap();
    drop(connection);
    let key = ProviderMessageKey::new(
        TradeSourceId::new("feed-primary").unwrap(),
        ProviderMessageId::new("message-1").unwrap(),
    );
    let failed = stored.apply_ingested_new_trade(
        key.clone(),
        NewTrade::new(
            MarketTradeId::new("trade-a").unwrap(),
            TradeRevision::new(1).unwrap(),
            None,
            "2024-06-17T09:10:00Z".parse::<MarketTimestamp>().unwrap(),
            "10".parse::<Price>().unwrap(),
            "2".parse::<Volume>().unwrap(),
        ),
    );
    assert!(matches!(failed, Err(StorageError::Sqlite(_))));
    assert_eq!(stored.event_count().unwrap(), 0);
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL"), None);

    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("DROP TRIGGER reject_provider_message;")
        .unwrap();
    drop(connection);
    let applied = stored
        .apply_ingested_new_trade(
            key,
            NewTrade::new(
                MarketTradeId::new("trade-a").unwrap(),
                TradeRevision::new(1).unwrap(),
                None,
                "2024-06-17T09:10:00Z".parse::<MarketTimestamp>().unwrap(),
                "10".parse::<Price>().unwrap(),
                "2".parse::<Volume>().unwrap(),
            ),
        )
        .unwrap();
    assert_eq!(
        applied
            .projection_update()
            .ledger_update()
            .current_trade()
            .unwrap()
            .sequence()
            .value(),
        1
    );
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(stored.provider_message_count().unwrap(), 1);
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("1"));
    drop(stored);
    remove_database(&path);
}

#[test]
fn fallback_allocator_reports_exhaustion_without_wrapping() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-max",
            trade("2024-06-17T09:10:00Z", u64::MAX, "10", "2"),
        ))
        .unwrap();
    let result = stored.apply_new_trade(NewTrade::new(
        MarketTradeId::new("trade-overflow").unwrap(),
        TradeRevision::new(1).unwrap(),
        None,
        "2024-06-17T09:11:00Z".parse::<MarketTimestamp>().unwrap(),
        "11".parse::<Price>().unwrap(),
        "3".parse::<Volume>().unwrap(),
    ));
    assert!(matches!(
        result,
        Err(StorageError::TradeSequenceExhausted { .. })
    ));
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(
        high_water_mark(&path, "NASDAQ:AAPL").as_deref(),
        Some("18446744073709551615")
    );
    drop(stored);
    remove_database(&path);
}

#[test]
fn provider_fallback_replay_reuses_the_original_sequence() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let key = ProviderMessageKey::new(
        TradeSourceId::new("feed-primary").unwrap(),
        ProviderMessageId::new("message-replay").unwrap(),
    );
    let args = || {
        (
            MarketTradeId::new("trade-replay").unwrap(),
            TradeRevision::new(1).unwrap(),
            None,
            "2024-06-17T09:10:00Z".parse::<MarketTimestamp>().unwrap(),
            "10".parse::<Price>().unwrap(),
            "2".parse::<Volume>().unwrap(),
        )
    };
    let (id, revision, source, timestamp, price, volume) = args();
    let first = stored
        .apply_ingested_new_trade(
            key.clone(),
            NewTrade::new(id, revision, source, timestamp, price, volume),
        )
        .unwrap();
    let (id, revision, source, timestamp, price, volume) = args();
    let replay = stored
        .apply_ingested_new_trade(
            key,
            NewTrade::new(id, revision, source, timestamp, price, volume),
        )
        .unwrap();
    assert_eq!(
        first.disposition(),
        candela_storage::IngestedTradeDisposition::Appended
    );
    assert_eq!(
        replay.disposition(),
        candela_storage::IngestedTradeDisposition::DuplicateMessage
    );
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(stored.provider_message_count().unwrap(), 1);
    assert_eq!(high_water_mark(&path, "NASDAQ:AAPL").as_deref(), Some("1"));
    drop(stored);
    remove_database(&path);
}
