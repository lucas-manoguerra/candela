# ADR-0024: Durable per-instrument trade sequence allocation

- Status: Accepted
- Date: 2026-12-08

## Context

`TradeSequence` is the deterministic tie-breaker for executions with equal timestamps. It is distinct from a provider message ID, canonical trade identity, lifecycle revision, and provider sequence number. The domain validates uniqueness of the active `(timestamp, sequence)` order key, while the durable event journal preserves the sequence assigned to every accepted lifecycle event.

The provider-neutral ingestion contract requires a durable fallback when a provider does not expose a documented sequence with sufficient per-instrument ordering guarantees. A process-local counter is insufficient: restart must not reuse a sequence already committed to the journal. A separate reservation transaction is also insufficient because a crash could persist an allocation without its corresponding financial event.

## Decision

- Keep sequence allocation in `candela-storage`; `candela-domain` continues to define and validate `TradeSequence` without depending on persistence.
- Scope the fallback high-water mark to one `InstrumentId`, matching the event journal and its single-writer coordinator lock.
- Persist the high-water mark as canonical unsigned decimal text so the complete `u64` range is supported without narrowing to SQLite's signed integer range.
- Allocate the fallback sequence as `high_water + 1`, starting at `1` for an instrument with no prior sequenced event, using checked arithmetic. Exhaustion at `u64::MAX` is an explicit storage error; wrapping or reusing a value is forbidden.
- Update the high-water mark in the same SQLite `BEGIN IMMEDIATE` transaction that commits the corresponding event (and, when applicable, its provider inbox key). Storage exposes `apply_new_trade` and `apply_ingested_new_trade`; the latter resolves an existing provider-message key to its original event before considering a new sequence, preserving idempotency on retry. There is no public durable-reservation API and no sequence is considered allocated until its event transaction commits.
- Every accepted event carrying an explicit sequence, including a provider-supplied sequence, advances the high-water mark to `max(current, supplied)`. This ensures later fallback values do not reuse an already observed value. Provider sequence values are not rewritten or conflated with fallback values.
- The provider adapter may pass through a provider sequence only when its documented scope and ordering semantics satisfy the instrument contract. Otherwise it requests fallback allocation. Delivery order alone is never treated as provider ordering.
- Preserve the distinction between global per-instrument sequence monotonicity and order-key uniqueness: the domain's active `(timestamp, sequence)` index remains authoritative for collision detection. A collision is rejected before durable publication; sequence values are not required to be globally unique when timestamps differ.
- Schema v3 adds `instrument_trade_sequences`. During schema migration from v1/v2, initialize allocator state from the maximum valid sequence already present in each instrument's journal. On open/recovery, reject malformed allocator state or any mismatch with the journal's observed maximum rather than silently risking reuse.
- Corrections retain the canonical execution's ordering identity unless a provider adapter's explicit contract supplies a corrected order key. Cancellations do not allocate a new sequence.
- Keep the allocator behind the storage coordinator API. Do not expose SQLite rows, transactions, or rusqlite types to the domain or ingestion contracts. Alternative persistence implementations must be able to satisfy the same allocation/commit contract.

## Consequences

- Restart recovery can continue fallback allocation without scanning or rebuilding a process-local counter, while the event journal remains the source of truth. The high-water table is a validated materialized index, not an independent source of truth.
- A committed event and its sequence high-water update are atomic. Failed validation or failed commits publish neither the event nor the new high-water mark.
- Provider ordering remains provider-specific and must be validated by adapters; the fallback allocator does not manufacture guarantees that a provider does not offer.
- The allocator is serialized by the existing per-instrument writer lock and SQLite write transaction. No additional async runtime, lock manager, or external dependency is required.
- The schema migration must preserve existing databases and validate historical sequence values. Tests must cover migration, restart, `u64::MAX`, explicit provider-sequence advancement, transaction rollback, and concurrent writer rejection.

## Validation requirements

- The next fallback sequence is strictly greater than every sequence committed for that instrument, including provider-supplied values.
- A failed event append leaves both journal and allocator state unchanged.
- Restart and migration preserve the next sequence without reuse.
- `u64::MAX` produces a typed exhaustion error and never wraps.
- Retrying an ingested fallback message reuses the original committed event and sequence rather than allocating a new value.
- Allocator state corruption or regression is surfaced during open/recovery.
- Two instruments maintain independent sequence state.
- Domain order-key collisions remain rejected and do not advance durable allocator state.