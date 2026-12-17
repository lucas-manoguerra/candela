# Durable trade-event storage

The `candela-storage` crate is the infrastructure boundary for durable market-trade lifecycle history. It depends on `candela-domain`; the domain crate does not depend on SQLite, filesystem APIs, or a serialization framework.

## SQLite event journal

The adapter uses `rusqlite` 0.43.0 with its bundled SQLite engine. The `rusqlite` 0.43.0 dependency requires Rust 1.89. The project intentionally tracks the latest stable compiler as its MSRV (currently 1.100.1); CI pins that baseline and also tests the rolling stable channel.

`SqliteMarketTradeProjection` coordinates an append-only SQLite journal with a `MarketTradeProjection` for one instrument. The journal is authoritative. It stores normalized `New`, `Corrected`, and `Cancelled` events, including canonical trade identity, revision, optional provider/feed identity, UTC timestamp, sequence, exact price, and exact volume.

The versioned SQLite schema currently uses `user_version` v3 migrations. It enforces `(instrument_id, trade_id, revision)` uniqueness, validates event payload shape, and installs triggers that reject updates and deletes. Schema v2 adds the append-only provider-message inbox; schema v3 adds the per-instrument trade-sequence high-water table. Migrations from v1/v2 preserve existing journal history and initialize sequence state from the maximum valid sequence already recorded. Exact duplicate events are idempotent; the same identity/revision with different content is rejected.

Financial values are stored as decimal text, not binary floating point. `u64` revisions/sequences and signed `i128` nanosecond timestamps are also stored as canonical decimal text to avoid narrowing to SQLite's signed 64-bit integer range.

## Opening and applying events

The application supplies the projection configuration (calendar, timeframe, and out-of-session policy) and a newly constructed empty projection. File-backed `open` creates missing parent directories; it does not choose an application data directory for the host:

```rust
use candela_storage::SqliteMarketTradeProjection;
use candela_domain::market_data::MarketTradeProjection;

let projection = MarketTradeProjection::new(
    instrument_id,
    calendar,
    timeframe,
    out_of_session_policy,
);
let mut persistent = SqliteMarketTradeProjection::open(
    "data/market-events.sqlite",
    projection,
)?;

// Startup replays the instrument's journal before returning.
// New lifecycle events are validated and projected before they are committed.
persistent.apply(event)?;
let current_bars = persistent.projection().bars();
```

`open` rejects a non-empty initial projection. It loads the ordered event batch, validates every lifecycle transition and order key through the domain replay API, builds the active ordered series once, and aggregates the final OHLCV projection once under the supplied configuration. Intermediate historical OHLCV states are not revalidated; the journal records events previously accepted by the coordinator. Recovery uses O(n) memory for the event batch; snapshots or streaming replay remain future optimizations if profiling justifies them. It returns only after the complete history is valid under the supplied configuration. `event_history()` is available when callers explicitly need an in-memory snapshot of the event list. Corrupt rows and lifecycle-validation failures identify the journal sequence; an incompatible final OHLCV projection is reported as an aggregation recovery error.

For a live event, the coordinator first applies it to a cloned projection. If domain validation or OHLCV aggregation fails, the journal is untouched. It then commits the event in an SQLite `IMMEDIATE` transaction. The candidate projection becomes visible only after the durable commit succeeds. A process crash after the database commit but before the in-memory swap is repaired by replay on the next open.

## Operational guarantees and limits

- File-backed databases use WAL mode, `synchronous=FULL`, foreign-key enforcement, and a five-second SQLite busy timeout. Use a local filesystem; WAL and advisory-lock behavior is not supported as a durability guarantee on network or cloud-synchronized folders.
- The adapter acquires an OS-level advisory lock file keyed by canonical database path and instrument. A second active coordinator for that instrument returns `StorageError::WriterAlreadyActive`; separate instruments can use the same database. The OS releases the lock on drop or process exit. Empty `.writer.lock` sidecars remain after release and must not be removed while a coordinator is active.
- The connection is synchronous and owned by the coordinator. Serialize calls to `apply`; do not share one coordinator for concurrent mutation.
- The journal is authoritative; OHLCV bars are rebuilt from it and are not persisted as independent rows. Calendar/timeframe/policy configuration is supplied by the application and is not stored with each event; changing it intentionally changes the rebuilt projection.
- Provider-message inbox keys are scoped by instrument, stable `TradeSourceId`, and `ProviderMessageId`. The key references its canonical journal event. `apply_ingested` commits a new event (when needed) and inbox key in one `BEGIN IMMEDIATE` transaction; exact key replay is idempotent, conflicting key reuse is rejected, and a new key for an already-journaled identical event is recorded without duplicating the event.
- The per-instrument sequence high-water mark is stored as canonical unsigned decimal text, covering the full `u64` range. `apply_new_trade` and `apply_ingested_new_trade` commit the fallback sequence advancement with the event (and inbox key when applicable). Explicit provider sequences also advance the high-water mark. Recovery validates the persisted value against the maximum sequence in the journal and rejects malformed or inconsistent state.
- WAL databases may have `-wal` and `-shm` sidecar files while open. The adapter does not yet expose a backup API. Do not copy only the main database file while active; use an external SQLite online-backup tool or stop writers, close all connections, and confirm the WAL has been checkpointed before copying.
- The writer lock and append-only triggers are advisory/application-level safeguards, not a security boundary against a privileged actor who can ignore locks, replace the database, or drop triggers. The journal is not cryptographically tamper-evident.
- Snapshots, pruning, encryption, concurrent writers for one instrument, and an adapter-owned online backup API are not part of this first version.

See [ADR-0022](../decisions/0022-durable-trade-event-journal-and-recovery.md) for the decision and trade-offs.

## Provider ingestion boundary

Provider trade-event ingestion is not yet implemented. This is separate from the instrument-metadata discovery pipeline in `candela-ingestion` and the Bybit market-metadata REST transport in `candela-provider-bybit`; neither currently ingests executions or appends trade lifecycle events. The accepted design places deterministic execution normalization and event coordination in `candela-ingestion`, with execution transport isolated in provider adapters. The adapter maps provider execution payloads to exact domain values and a stable provider/feed namespace; the coordinator resolves canonical trade identity, lifecycle revision, and deterministic `TradeSequence`, then submits events to the durable projection coordinator.

The storage prerequisites for this pipeline are already implemented: the provider-message inbox key and canonical event are committed atomically, and the durable per-instrument fallback sequence allocator commits its high-water update with the event. These guarantees support restart-safe storage idempotency and sequence allocation, but do not claim end-to-end exactly-once ingestion. Provider transport, execution normalization, canonical identity/revision coordination, provider-specific ordering semantics, and downstream notification/recovery remain application/ingestion work. See [ADR-0023](../decisions/0023-provider-neutral-market-data-ingestion.md) and [ADR-0024](../decisions/0024-durable-trade-sequence-allocation.md).
