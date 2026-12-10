use candela_domain::market_data::{
    MarketTradeAggregationError, MarketTradeLedgerError, MarketTradeProjectionError,
};
use thiserror::Error;

/// Error returned by durable trade-event storage and projection recovery.
#[derive(Debug, Error)]
pub enum StorageError {
    /// The database directory or file could not be created or accessed.
    #[error("storage filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    /// SQLite reported an I/O, transaction, schema, or query error.
    #[error("SQLite storage operation failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The database was created by a schema newer than this binary supports.
    #[error("database schema version {found} is newer than supported version {supported}")]
    UnsupportedSchemaVersion {
        /// Schema version found in the database.
        found: i64,
        /// Highest schema version supported by this binary.
        supported: i64,
    },
    /// A journal row could not be decoded into a valid domain event.
    #[error("persisted trade event at sequence {sequence} is corrupt: {reason}")]
    CorruptEvent {
        /// Durable journal sequence of the corrupt row.
        sequence: i64,
        /// Field-level decoding failure.
        reason: String,
    },
    /// An event revision already exists with different canonical content.
    #[error("trade {trade_id} revision {revision} already exists with different content")]
    EventRevisionConflict {
        /// Canonical trade identity.
        trade_id: String,
        /// Conflicting revision number.
        revision: String,
    },
    /// SQLite ignored an insert without a matching idempotency-key row.
    #[error("SQLite ignored an event journal insert without an existing matching revision")]
    IgnoredJournalInsert,
    /// The filesystem or SQLite build did not enter WAL mode for a file-backed database.
    #[error("SQLite WAL mode is unavailable (active journal mode: {found})")]
    WalModeUnavailable {
        /// Journal mode reported by SQLite.
        found: String,
    },
    /// Another coordinator already owns the exclusive writer lock for this instrument.
    #[error("another active storage coordinator owns instrument {instrument_id}")]
    WriterAlreadyActive {
        /// Instrument whose journal is already open for writing.
        instrument_id: String,
    },
    /// A provider message identifier was reused for different canonical event content.
    #[error(
        "provider message {message_id} from source {source_id} was reused with different content"
    )]
    ProviderMessageConflict {
        /// Provider/feed namespace.
        source_id: String,
        /// Provider-assigned message identifier.
        message_id: String,
    },
    /// The provider-message inbox count could not be represented by the host usize.
    #[error("provider message inbox count exceeds the platform addressable range")]
    InvalidProviderMessageCount,
    /// The event journal count could not be represented by the host usize.
    #[error("event journal count exceeds the platform addressable range")]
    InvalidEventCount,
    /// A persisted per-instrument sequence high-water mark is malformed or non-canonical.
    #[error("persisted trade sequence high-water mark is invalid")]
    InvalidTradeSequenceState,
    /// The persisted high-water mark differs from the maximum sequence in the event journal.
    #[error(
        "persisted trade sequence state does not match the journal for instrument {instrument_id}"
    )]
    TradeSequenceStateMismatch {
        /// Instrument whose durable sequence state is inconsistent.
        instrument_id: String,
    },
    /// No fallback sequence remains after the instrument reached the maximum `u64` value.
    #[error("trade sequence space is exhausted for instrument {instrument_id}")]
    TradeSequenceExhausted {
        /// Instrument whose sequence space is exhausted.
        instrument_id: String,
    },
    /// Recovery requires a fresh, empty in-memory projection.
    #[error("trade projection supplied for recovery must have an empty ledger")]
    NonEmptyProjection,
    /// A live lifecycle event failed domain validation or OHLCV aggregation.
    #[error("trade projection rejected the lifecycle event: {0}")]
    Projection(#[from] MarketTradeProjectionError),
    /// A persisted event failed ledger validation during ordered recovery.
    #[error("trade event at journal sequence {sequence:?} cannot be replayed: {source}")]
    RecoveryProjection {
        /// Durable journal sequence, absent only if final series materialization failed.
        sequence: Option<i64>,
        /// Domain lifecycle validation error.
        #[source]
        source: MarketTradeLedgerError,
    },
    /// The in-memory candidate and durable journal reported inconsistent dispositions.
    #[error("durable trade journal and in-memory projection are inconsistent")]
    ProjectionJournalMismatch,
    /// Recovered trades could not be aggregated using the configured calendar/policy.
    #[error("recovered trade history cannot be projected into OHLCV bars: {0}")]
    RecoveryAggregation(#[source] MarketTradeAggregationError),
}
