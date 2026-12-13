# ADR-0022: Durable trade-event journal and deterministic recovery

- Status: Accepted
- Date: 2026-12-08

## Context

`MarketTradeLedger` and `MarketTradeProjection` are intentionally in-memory. Persisting only the latest trade state or derived OHLCV bars would lose lifecycle history and make corrections, cancellation tombstones, and deterministic recovery harder to audit. Persistence must not introduce database or serialization dependencies into `candela-domain`, and a successful durable write must not be separated from the corresponding in-memory publication by a failure-prone operation.

## Decision

- Add a dedicated `candela-storage` infrastructure crate. It depends on `candela-domain`; the domain remains independent of storage, SQL, filesystem APIs, and serialization frameworks.
- Use SQLite through `rusqlite` 0.43.0 with the bundled SQLite amalgamation. Its dependency `libsqlite3-sys` 0.40.0 includes the patched SQLite release and is not affected by RUSTSEC-2026-0459. `rusqlite` 0.43.0 declares Rust 1.89. Raise the workspace MSRV from 1.85 to the latest stable Rust release (1.100.1 at this decision date), following the project policy of tracking current stable rather than merely the dependency minimum. CI pins that compiler and also validates the rolling stable channel. Do not suppress the advisory or rely on a system SQLite installation. Use `fs4` 1.1.1 for cross-platform advisory file locks; its declared MSRV is Rust 1.75 and its license is MIT OR Apache-2.0. SQLite provides embedded cross-platform operation, mature ACID transactions, WAL recovery, and a permissive public-domain SQLite engine; the Rust wrapper is MIT licensed.
- Persist normalized `MarketTradeEvent` records in an append-only, instrument-scoped journal. Keep canonical identity, revision, event kind, provider/feed provenance, UTC timestamp, sequence, and exact decimal price/volume as typed columns. Decimal values and unsigned 64-bit values are stored as canonical decimal text; signed nanosecond timestamps are stored as decimal text so the complete domain ranges are retained without narrowing to SQLite's signed 64-bit integer.
- Enforce uniqueness on `(instrument_id, trade_id, revision)`. An exact duplicate append is idempotent; reusing the same revision with different content is a conflict. Database triggers reject update/delete operations on the event journal.
- Use SQLite WAL mode and `synchronous=FULL` for durable commits. Configure a bounded busy timeout and enable foreign-key enforcement. Apply schema changes through the SQLite `user_version` migration number; reject databases created by a newer unsupported schema.
- Introduce `SqliteMarketTradeProjection` as the application-facing transaction coordinator. It owns the SQLite journal and a `MarketTradeProjection`. On startup, it requires an empty projection, loads that instrument's events in journal order, validates them through the domain's atomic batch-replay API, materializes the ordered trade series once, and aggregates OHLCV once. It publishes the recovered projection only if the complete replay succeeds.
- For a live event, first apply it to a cloned candidate projection. If validation/aggregation fails, nothing is written. Then append the event in one SQLite transaction. Only after the durable append succeeds is the candidate projection moved into the published in-memory state. A process crash after the SQLite commit but before the in-memory move is repaired by replay on next startup.
- Do not persist materialized OHLCV bars. They are derived data and are rebuilt from the authoritative journal using the caller-supplied calendar, timeframe, and out-of-session policy. These projection settings remain application configuration, not event payload.
- Keep SQLite connections owned by one synchronous storage object; callers serialize mutation. Acquire an OS-level advisory lock file keyed by the canonical database path and instrument before schema migration/recovery, and hold it for the coordinator lifetime. A second active coordinator for the same instrument is rejected; different instruments may share one database. The OS releases the lock when the file handle closes or the process exits. Lock files remain as empty sidecars after release. Do not add async runtimes, connection pools, automatic compaction, event pruning, encryption, or snapshotting in this initial slice.

## Consequences

- The normalized trade lifecycle history is durable and can reconstruct the ledger and bars after process restart. Recovery currently materializes the ordered event history in memory (O(n)), validates it in one ledger replay pass using a maintained order-key index, then materializes the active series and OHLCV bars once. This avoids repeated full-series rebuilds; snapshots or streaming replay can be introduced if measured journal sizes require them.
- The domain remains portable and testable without SQLite. A per-instrument advisory writer lock prevents stale in-memory projections from being maintained by multiple active coordinators.
- The append-only journal preserves correction/cancellation history and exact financial values.
- Every accepted live event incurs one projection clone/rebuild and one SQLite transaction. This is a correctness-first baseline; benchmarks will guide future snapshots or incremental projection work.
- Changing calendar/timeframe configuration can intentionally rebuild the same event history into a different OHLCV view. Reproducing a historical view requires retaining the relevant application configuration/version separately.
- WAL creates `-wal` and `-shm` sidecar files while a database is open; backups must use SQLite's backup API or a coordinated checkpoint/close, not copy only the main database file. Per-instrument `.writer.lock` sidecars are lock handles, not event data, and should not be removed while a coordinator is active.

## Validation

Integration tests cover append/reopen/batch replay, corrections and cancellation recovery, intermediate order-key conflict detection, exact duplicate idempotency, revision conflicts, instrument isolation, projection rollback before persistence, schema-version rejection, single-writer locking, WAL mode, and append-only journal enforcement. Stable Rust and the workspace MSRV are both required.
