use rusqlite::{Connection, TransactionBehavior};

use crate::{error::StorageError, trade_sequence_store};

const SCHEMA_VERSION: i64 = 3;
const SCHEMA: &str = "
CREATE TABLE market_trade_events (
    event_sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    instrument_id TEXT NOT NULL,
    trade_id TEXT NOT NULL,
    revision TEXT NOT NULL,
    event_kind TEXT NOT NULL CHECK (event_kind IN ('new', 'corrected', 'cancelled')),
    source_id TEXT,
    external_trade_id TEXT,
    timestamp_ns TEXT,
    trade_sequence TEXT,
    price TEXT,
    volume TEXT,
    UNIQUE (instrument_id, trade_id, revision),
    CHECK ((source_id IS NULL) = (external_trade_id IS NULL)),
    CHECK (
        (event_kind = 'cancelled' AND timestamp_ns IS NULL AND trade_sequence IS NULL AND price IS NULL AND volume IS NULL)
        OR
        (event_kind IN ('new', 'corrected') AND timestamp_ns IS NOT NULL AND trade_sequence IS NOT NULL AND price IS NOT NULL AND volume IS NOT NULL)
    )
);
CREATE INDEX market_trade_events_instrument_sequence
    ON market_trade_events (instrument_id, event_sequence);
CREATE TRIGGER market_trade_events_no_update
BEFORE UPDATE ON market_trade_events
BEGIN
    SELECT RAISE(ABORT, 'market trade event journal is append-only');
END;
CREATE TRIGGER market_trade_events_no_delete
BEFORE DELETE ON market_trade_events
BEGIN
    SELECT RAISE(ABORT, 'market trade event journal is append-only');
END;
";

pub(crate) fn migrate(connection: &mut Connection) -> Result<(), StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version =
        transaction.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?;

    match version {
        SCHEMA_VERSION => transaction.commit().map_err(StorageError::from),
        0 => {
            transaction.execute_batch(SCHEMA)?;
            transaction.pragma_update(None, "user_version", 1)?;
            migrate_provider_messages(&transaction)?;
            trade_sequence_store::migrate(&transaction)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            transaction.commit()?;
            Ok(())
        }
        1 => {
            migrate_provider_messages(&transaction)?;
            trade_sequence_store::migrate(&transaction)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            transaction.commit()?;
            Ok(())
        }
        2 => {
            trade_sequence_store::migrate(&transaction)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            transaction.commit()?;
            Ok(())
        }
        found => Err(StorageError::UnsupportedSchemaVersion {
            found,
            supported: SCHEMA_VERSION,
        }),
    }
}
fn migrate_provider_messages(transaction: &rusqlite::Transaction<'_>) -> Result<(), StorageError> {
    transaction.execute_batch(
        "
        CREATE UNIQUE INDEX market_trade_events_instrument_event_sequence
            ON market_trade_events (instrument_id, event_sequence);
        CREATE TABLE provider_messages (
            instrument_id TEXT NOT NULL,
            source_id TEXT NOT NULL,
            message_id TEXT NOT NULL,
            event_sequence INTEGER NOT NULL,
            PRIMARY KEY (instrument_id, source_id, message_id),
            FOREIGN KEY (instrument_id, event_sequence)
                REFERENCES market_trade_events(instrument_id, event_sequence)
        );
        CREATE INDEX provider_messages_event_sequence
            ON provider_messages (event_sequence);
        CREATE TRIGGER provider_messages_no_update
        BEFORE UPDATE ON provider_messages
        BEGIN
            SELECT RAISE(ABORT, 'provider message inbox is append-only');
        END;
        CREATE TRIGGER provider_messages_no_delete
        BEFORE DELETE ON provider_messages
        BEGIN
            SELECT RAISE(ABORT, 'provider message inbox is append-only');
        END;
        ",
    )?;
    Ok(())
}
