mod common;

use candela_domain::market_data::TradeSourceId;
use candela_storage::{
    IngestedTradeDisposition, ProviderMessageId, ProviderMessageKey, SqliteMarketTradeProjection,
    StorageError,
};
use common::*;
use rusqlite::Connection;

fn message_key(message_id: &str) -> ProviderMessageKey {
    ProviderMessageKey::new(
        TradeSourceId::new("feed-primary").unwrap(),
        ProviderMessageId::new(message_id).unwrap(),
    )
}

#[test]
fn exact_provider_message_replay_is_deduplicated() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let event = new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2"));

    let first = stored
        .apply_ingested(message_key("message-1"), event.clone())
        .unwrap();
    let duplicate = stored
        .apply_ingested(message_key("message-1"), event)
        .unwrap();

    assert_eq!(first.disposition(), IngestedTradeDisposition::Appended);
    assert_eq!(
        duplicate.disposition(),
        IngestedTradeDisposition::DuplicateMessage
    );
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(stored.provider_message_count().unwrap(), 1);
    drop(stored);
    remove_database(&path);
}

#[test]
fn different_provider_messages_for_one_event_share_one_journal_row() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let event = new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2"));

    let first = stored
        .apply_ingested(message_key("message-1"), event.clone())
        .unwrap();
    let duplicate = stored
        .apply_ingested(message_key("message-2"), event)
        .unwrap();

    assert_eq!(first.disposition(), IngestedTradeDisposition::Appended);
    assert_eq!(
        duplicate.disposition(),
        IngestedTradeDisposition::DuplicateEvent
    );
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(stored.provider_message_count().unwrap(), 2);
    drop(stored);
    remove_database(&path);
}

#[test]
fn reusing_a_provider_message_id_with_different_content_is_rejected_atomically() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply_ingested(
            message_key("message-1"),
            new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2")),
        )
        .unwrap();
    let before = stored.projection().clone();

    let result = stored.apply_ingested(
        message_key("message-1"),
        new_event("trade-b", trade("2024-06-17T09:11:00Z", 2, "11", "3")),
    );

    assert!(matches!(
        result,
        Err(StorageError::ProviderMessageConflict { .. })
    ));
    assert_eq!(stored.projection(), &before);
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(stored.provider_message_count().unwrap(), 1);
    drop(stored);
    remove_database(&path);
}

#[test]
fn provider_message_deduplication_survives_process_recovery() {
    let path = database_path();
    let event = new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2"));
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply_ingested(message_key("message-1"), event.clone())
        .unwrap();
    drop(stored);

    let mut recovered =
        SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let duplicate = recovered
        .apply_ingested(message_key("message-1"), event)
        .unwrap();

    assert_eq!(
        duplicate.disposition(),
        IngestedTradeDisposition::DuplicateMessage
    );
    assert_eq!(recovered.event_count().unwrap(), 1);
    assert_eq!(recovered.provider_message_count().unwrap(), 1);
    drop(recovered);
    remove_database(&path);
}

#[test]
fn migrates_an_existing_version_one_database_to_the_provider_inbox() {
    let path = database_path();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE market_trade_events (
            event_sequence INTEGER PRIMARY KEY AUTOINCREMENT,
            instrument_id TEXT NOT NULL,
            trade_id TEXT NOT NULL,
            revision TEXT NOT NULL,
            event_kind TEXT NOT NULL,
            source_id TEXT,
            external_trade_id TEXT,
            timestamp_ns TEXT,
            trade_sequence TEXT,
            price TEXT,
            volume TEXT,
            UNIQUE (instrument_id, trade_id, revision)
        );
        INSERT INTO market_trade_events (
            instrument_id, trade_id, revision, event_kind, source_id, external_trade_id,
            timestamp_ns, trade_sequence, price, volume
        ) VALUES (
            'NASDAQ:AAPL', 'trade-a', '1', 'new', 'feed-primary', 'trade-a',
            '1718615400000000000', '1', '10', '2'
        );
        PRAGMA user_version = 1;",
        )
        .unwrap();
    drop(connection);

    let stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();

    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(stored.provider_message_count().unwrap(), 0);
    assert_eq!(stored.projection().ledger().active_count(), 1);
    drop(stored);
    remove_database(&path);
}
#[test]
fn conflicting_reuse_is_reported_before_domain_revision_validation() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply_ingested(
            message_key("message-1"),
            new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2")),
        )
        .unwrap();

    let result = stored.apply_ingested(
        message_key("message-1"),
        new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "99", "2")),
    );

    assert!(matches!(
        result,
        Err(StorageError::ProviderMessageConflict { .. })
    ));
    assert_eq!(stored.event_count().unwrap(), 1);
    assert_eq!(stored.provider_message_count().unwrap(), 1);
    drop(stored);
    remove_database(&path);
}

#[test]
fn inbox_insert_failure_rolls_back_the_event_and_projection_candidate() {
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
    let before = stored.projection().clone();

    let result = stored.apply_ingested(
        message_key("message-1"),
        new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2")),
    );

    assert!(matches!(result, Err(StorageError::Sqlite(_))));
    assert_eq!(stored.projection(), &before);
    assert_eq!(stored.event_count().unwrap(), 0);
    assert_eq!(stored.provider_message_count().unwrap(), 0);
    drop(stored);
    remove_database(&path);
}

#[test]
fn correction_and_cancellation_messages_are_idempotent() {
    use candela_domain::market_data::{MarketTradeEvent, MarketTradeId, TradeRevision};

    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply_ingested(
            message_key("message-new"),
            new_event("trade-a", trade("2024-06-17T09:10:00Z", 1, "10", "2")),
        )
        .unwrap();
    let correction = correction("trade-a", 2, trade("2024-06-17T09:20:00Z", 2, "12", "3"));
    let corrected = stored
        .apply_ingested(message_key("message-correction"), correction.clone())
        .unwrap();
    let duplicate_correction = stored
        .apply_ingested(message_key("message-correction"), correction)
        .unwrap();
    assert_eq!(corrected.disposition(), IngestedTradeDisposition::Appended);
    assert_eq!(
        duplicate_correction.disposition(),
        IngestedTradeDisposition::DuplicateMessage
    );

    let cancellation = MarketTradeEvent::Cancelled {
        trade_id: MarketTradeId::new("trade-a").unwrap(),
        revision: TradeRevision::new(3).unwrap(),
        source_identity: Some(source_identity("trade-a")),
    };
    let cancelled = stored
        .apply_ingested(message_key("message-cancel"), cancellation.clone())
        .unwrap();
    let duplicate_cancellation = stored
        .apply_ingested(message_key("message-cancel"), cancellation)
        .unwrap();

    assert_eq!(cancelled.disposition(), IngestedTradeDisposition::Appended);
    assert_eq!(
        duplicate_cancellation.disposition(),
        IngestedTradeDisposition::DuplicateMessage
    );
    assert_eq!(stored.event_count().unwrap(), 3);
    assert_eq!(stored.provider_message_count().unwrap(), 3);
    assert_eq!(stored.projection().ledger().active_count(), 0);
    drop(stored);
    remove_database(&path);
}
#[test]
fn inbox_foreign_key_cannot_reference_another_instruments_event() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    stored
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 1, "10", "2"),
        ))
        .unwrap();
    drop(stored);

    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    let event_sequence = connection
        .query_row(
            "SELECT event_sequence FROM market_trade_events WHERE instrument_id = 'NASDAQ:AAPL'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap();
    let result = connection.execute(
        "INSERT INTO provider_messages (instrument_id, source_id, message_id, event_sequence)
         VALUES ('NASDAQ:MSFT', 'feed-primary', 'wrong-instrument', ?1)",
        [event_sequence],
    );

    assert!(result.is_err());
    drop(connection);
    remove_database(&path);
}
