use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    time::Duration,
};

use fs4::{FileExt, TryLockError};

use candela_domain::{instrument::InstrumentId, market_data::MarketTradeEvent};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::{
    error::StorageError,
    event_codec,
    provider_message::{IngestedTradeDisposition, ProviderMessageKey},
    provider_message_store,
};

const SCHEMA_VERSION: i64 = 2;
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

pub(crate) struct SqliteTradeEventStore {
    connection: Connection,
    instrument_id: InstrumentId,
    _writer_lock: Option<File>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppendDisposition {
    Appended,
    Duplicate,
}

pub(crate) struct StoredEventRow {
    pub(crate) sequence: i64,
    pub(crate) trade_id: String,
    pub(crate) revision: String,
    pub(crate) event_kind: String,
    pub(crate) source_id: Option<String>,
    pub(crate) external_trade_id: Option<String>,
    pub(crate) timestamp_ns: Option<String>,
    pub(crate) trade_sequence: Option<String>,
    pub(crate) price: Option<String>,
    pub(crate) volume: Option<String>,
}

impl SqliteTradeEventStore {
    pub(crate) fn open(
        path: impl AsRef<Path>,
        instrument_id: InstrumentId,
    ) -> Result<Self, StorageError> {
        let path = path.as_ref();
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        let canonical_path = std::fs::canonicalize(path)?;
        let writer_lock = acquire_writer_lock(&canonical_path, &instrument_id)?;
        Self::from_connection(connection, instrument_id, Some(writer_lock), true)
    }

    pub(crate) fn open_in_memory(instrument_id: InstrumentId) -> Result<Self, StorageError> {
        Self::from_connection(Connection::open_in_memory()?, instrument_id, None, false)
    }

    fn from_connection(
        mut connection: Connection,
        instrument_id: InstrumentId,
        writer_lock: Option<File>,
        require_wal: bool,
    ) -> Result<Self, StorageError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut connection)?;
        if require_wal {
            connection.pragma_update(None, "journal_mode", "WAL")?;
            let mode = connection
                .pragma_query_value(None, "journal_mode", |row| row.get::<_, String>(0))?;
            if !mode.eq_ignore_ascii_case("wal") {
                return Err(StorageError::WalModeUnavailable { found: mode });
            }
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        Ok(Self {
            connection,
            instrument_id,
            _writer_lock: writer_lock,
        })
    }

    pub(crate) fn append(
        &mut self,
        event: &MarketTradeEvent,
    ) -> Result<AppendDisposition, StorageError> {
        let encoded = event_codec::encode(event);
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = transaction.execute(
            "INSERT OR IGNORE INTO market_trade_events (
                instrument_id, trade_id, revision, event_kind, source_id,
                external_trade_id, timestamp_ns, trade_sequence, price, volume
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                self.instrument_id.as_str(),
                encoded.trade_id,
                encoded.revision,
                encoded.event_kind,
                encoded.source_id,
                encoded.external_trade_id,
                encoded.timestamp_ns,
                encoded.trade_sequence,
                encoded.price,
                encoded.volume,
            ],
        )?;

        if changed == 1 {
            transaction.commit()?;
            return Ok(AppendDisposition::Appended);
        }

        let existing = transaction
            .query_row(
                "SELECT event_sequence, trade_id, revision, event_kind, source_id,
                    external_trade_id, timestamp_ns, trade_sequence, price, volume
             FROM market_trade_events
             WHERE instrument_id = ?1 AND trade_id = ?2 AND revision = ?3",
                params![
                    self.instrument_id.as_str(),
                    encoded.trade_id,
                    encoded.revision
                ],
                read_event_row,
            )
            .optional()?;

        let Some(existing) = existing else {
            return Err(StorageError::IgnoredJournalInsert);
        };
        let sequence = existing.sequence;
        let persisted =
            event_codec::decode(existing).map_err(|source| StorageError::CorruptEvent {
                sequence,
                reason: source.to_string(),
            })?;
        if persisted != *event {
            return Err(StorageError::EventRevisionConflict {
                trade_id: encoded.trade_id,
                revision: encoded.revision,
            });
        }

        transaction.commit()?;
        Ok(AppendDisposition::Duplicate)
    }

    pub(crate) fn validate_provider_message(
        &self,
        key: &ProviderMessageKey,
        event: &MarketTradeEvent,
    ) -> Result<(), StorageError> {
        provider_message_store::validate(&self.connection, &self.instrument_id, key, event)
    }

    pub(crate) fn append_ingested(
        &mut self,
        key: &ProviderMessageKey,
        event: &MarketTradeEvent,
    ) -> Result<IngestedTradeDisposition, StorageError> {
        provider_message_store::append(&mut self.connection, &self.instrument_id, key, event)
    }

    pub(crate) fn provider_message_count(&self) -> Result<usize, StorageError> {
        provider_message_store::count(&self.connection, &self.instrument_id)
    }
    pub(crate) fn replay_events(
        &self,
        mut visit: impl FnMut(i64, MarketTradeEvent) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT event_sequence, trade_id, revision, event_kind, source_id,
                    external_trade_id, timestamp_ns, trade_sequence, price, volume
             FROM market_trade_events
             WHERE instrument_id = ?1
             ORDER BY event_sequence ASC",
        )?;
        let rows = statement.query_map([self.instrument_id.as_str()], read_event_row)?;
        for row in rows {
            let row = row?;
            let sequence = row.sequence;
            let event = event_codec::decode(row).map_err(|source| StorageError::CorruptEvent {
                sequence,
                reason: source.to_string(),
            })?;
            visit(sequence, event)?;
        }
        Ok(())
    }
    pub(crate) fn event_count(&self) -> Result<usize, StorageError> {
        let count = self.connection.query_row(
            "SELECT COUNT(*) FROM market_trade_events WHERE instrument_id = ?1",
            [self.instrument_id.as_str()],
            |row| row.get::<_, i64>(0),
        )?;
        usize::try_from(count).map_err(|_| StorageError::InvalidEventCount)
    }
}

fn acquire_writer_lock(
    database_path: &Path,
    instrument_id: &InstrumentId,
) -> Result<File, StorageError> {
    let mut lock_path = database_path.as_os_str().to_os_string();
    lock_path.push(format!(
        ".{:016x}.writer.lock",
        instrument_lock_hash(instrument_id)
    ));
    let lock_file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(PathBuf::from(lock_path))?;

    match FileExt::try_lock(&lock_file) {
        Ok(()) => Ok(lock_file),
        Err(TryLockError::WouldBlock) => Err(StorageError::WriterAlreadyActive {
            instrument_id: instrument_id.to_string(),
        }),
        Err(TryLockError::Error(error)) => Err(StorageError::Io(error)),
    }
}

/// Stable FNV-1a lock naming; collisions can over-serialize but cannot bypass a lock.
fn instrument_lock_hash(instrument_id: &InstrumentId) -> u64 {
    instrument_id
        .as_str()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}
fn migrate(connection: &mut Connection) -> Result<(), StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version =
        transaction.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?;

    match version {
        SCHEMA_VERSION => transaction.commit().map_err(StorageError::from),
        0 => {
            transaction.execute_batch(SCHEMA)?;
            transaction.pragma_update(None, "user_version", 1)?;
            migrate_provider_messages(&transaction)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            transaction.commit()?;
            Ok(())
        }
        1 => {
            migrate_provider_messages(&transaction)?;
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
pub(crate) fn read_event_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredEventRow> {
    Ok(StoredEventRow {
        sequence: row.get(0)?,
        trade_id: row.get(1)?,
        revision: row.get(2)?,
        event_kind: row.get(3)?,
        source_id: row.get(4)?,
        external_trade_id: row.get(5)?,
        timestamp_ns: row.get(6)?,
        trade_sequence: row.get(7)?,
        price: row.get(8)?,
        volume: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::SqliteTradeEventStore;
    use candela_domain::instrument::InstrumentId;

    #[test]
    fn bundled_sqlite_engine_includes_the_security_fix() {
        let store =
            SqliteTradeEventStore::open_in_memory(InstrumentId::new("NASDAQ:AAPL").unwrap())
                .unwrap();
        let version = store
            .connection
            .query_row("SELECT sqlite_version()", [], |row| row.get::<_, String>(0))
            .unwrap();
        let mut components = version.split('.').map(|part| part.parse::<u32>().unwrap());
        let parsed = (
            components.next().unwrap(),
            components.next().unwrap(),
            components.next().unwrap(),
        );

        assert!(
            parsed >= (3, 54, 0),
            "bundled SQLite {version} predates the security fix in 3.54.0"
        );
    }
    #[test]
    fn configures_full_synchronous_mode() {
        let store =
            SqliteTradeEventStore::open_in_memory(InstrumentId::new("NASDAQ:AAPL").unwrap())
                .unwrap();
        let synchronous = store
            .connection
            .pragma_query_value(None, "synchronous", |row| row.get::<_, i64>(0))
            .unwrap();

        assert_eq!(synchronous, 2);
    }
}
