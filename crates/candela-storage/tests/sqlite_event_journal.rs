mod common;

use candela_storage::{SqliteMarketTradeProjection, StorageError};
use common::*;
use rusqlite::Connection;

#[test]
fn rejects_a_database_with_a_newer_schema_version() {
    let path = database_path();
    let connection = Connection::open(&path).unwrap();
    connection.pragma_update(None, "user_version", 99).unwrap();
    drop(connection);

    let result = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL"));

    assert!(matches!(
        result,
        Err(StorageError::UnsupportedSchemaVersion {
            found: 99,
            supported: 3
        })
    ));
    remove_database(&path);
}

#[test]
fn event_journal_rejects_update_and_delete_mutations() {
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
    assert!(
        connection
            .execute("UPDATE market_trade_events SET price = '99'", [])
            .is_err()
    );
    assert!(
        connection
            .execute("DELETE FROM market_trade_events", [])
            .is_err()
    );
    drop(connection);
    remove_database(&path);
}

#[test]
fn recovery_requires_a_fresh_projection() {
    let path = database_path();
    let mut initial = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    initial
        .apply(new_event(
            "trade-a",
            trade("2024-06-17T09:10:00Z", 1, "10", "2"),
        ))
        .unwrap();
    let non_empty = initial.projection().clone();
    drop(initial);

    let result = SqliteMarketTradeProjection::open(&path, non_empty);

    assert!(matches!(result, Err(StorageError::NonEmptyProjection)));
    remove_database(&path);
}

#[test]
fn sqlite_append_failure_does_not_publish_the_candidate_projection() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER reject_test_insert BEFORE INSERT ON market_trade_events
             BEGIN SELECT RAISE(ABORT, 'simulated storage failure'); END;",
        )
        .unwrap();
    drop(connection);
    let before = stored.projection().clone();

    let result = stored.apply(new_event(
        "trade-a",
        trade("2024-06-17T09:10:00Z", 1, "10", "2"),
    ));

    assert!(matches!(result, Err(StorageError::Sqlite(_))));
    assert_eq!(stored.projection(), &before);
    assert_eq!(stored.event_count().unwrap(), 0);
    drop(stored);
    remove_database(&path);
}

#[test]
fn recovery_rejects_rows_that_cannot_be_decoded_into_domain_events() {
    let path = database_path();
    let stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    drop(stored);
    let connection = Connection::open(&path).unwrap();
    connection.execute(
        "INSERT INTO market_trade_events (
            instrument_id, trade_id, revision, event_kind,
            timestamp_ns, trade_sequence, price, volume
         ) VALUES ('NASDAQ:AAPL', 'corrupt', '1', 'new', '1718615400000000000', '1', 'not-a-price', '2')",
        [],
    ).unwrap();
    drop(connection);

    let result = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL"));

    assert!(matches!(result, Err(StorageError::CorruptEvent { .. })));
    remove_database(&path);
}

#[test]
fn enforces_one_live_writer_per_instrument_and_releases_lock_on_drop() {
    let path = database_path();
    let first = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();

    let concurrent = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL"));
    assert!(matches!(
        concurrent,
        Err(StorageError::WriterAlreadyActive { .. })
    ));

    drop(first);
    let reopened = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL"));
    assert!(reopened.is_ok());
    drop(reopened);
    remove_database(&path);
}

#[test]
fn file_backed_database_enters_wal_mode() {
    let path = database_path();
    let stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    let connection = Connection::open(&path).unwrap();
    let journal_mode = connection
        .pragma_query_value(None, "journal_mode", |row| row.get::<_, String>(0))
        .unwrap();

    assert_eq!(journal_mode, "wal");
    drop(connection);
    drop(stored);
    remove_database(&path);
}

#[test]
fn recovery_reports_the_journal_sequence_of_an_invalid_lifecycle_event() {
    let path = database_path();
    let stored = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL")).unwrap();
    drop(stored);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "INSERT INTO market_trade_events (
            instrument_id, trade_id, revision, event_kind,
            timestamp_ns, trade_sequence, price, volume
         ) VALUES
            ('NASDAQ:AAPL', 'trade-a', '1', 'new', '1718615400000000000', '1', '10', '1'),
            ('NASDAQ:AAPL', 'trade-b', '1', 'new', '1718615400000000000', '1', '11', '1');",
        )
        .unwrap();
    drop(connection);

    let result = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL"));

    assert!(matches!(
        result,
        Err(StorageError::RecoveryProjection {
            sequence: Some(2),
            source: candela_domain::market_data::MarketTradeLedgerError::DuplicateOrderKey { .. }
        })
    ));
    remove_database(&path);
}

#[test]
fn recovery_rebuilds_projection_under_the_current_out_of_session_policy() {
    let path = database_path();
    let mut stored = SqliteMarketTradeProjection::open(
        &path,
        projection_with_policy(
            "NASDAQ:AAPL",
            candela_domain::market_data::OutOfSessionTradePolicy::Ignore,
        ),
    )
    .unwrap();
    stored
        .apply(new_event(
            "outside-session",
            trade("2024-06-17T13:10:00Z", 1, "10", "2"),
        ))
        .unwrap();
    drop(stored);

    let result = SqliteMarketTradeProjection::open(&path, projection("NASDAQ:AAPL"));

    assert!(matches!(result, Err(StorageError::RecoveryAggregation(_))));
    remove_database(&path);
}
