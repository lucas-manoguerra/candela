# ADR-0020: Transactional market-trade lifecycle ledger

- Status: Accepted
- Date: 2026-12-08

## Context

ADR-0019 defines canonical trade identity, source-scoped external identity, monotonic revisions, and explicit `New`, `Corrected`, and `Cancelled` events. The current `MarketTradeSeries` is append/update oriented and has no identity index or deletion operation. Applying a correction directly to it could leave the identity state and ordered observations inconsistent, especially when a correction changes an order key or collides with another trade.

## Decision

- Add an instrument-scoped `MarketTradeLedger` as the authoritative in-memory owner of lifecycle state and its derived active `MarketTradeSeries`.
- Keep one record per canonical `MarketTradeId`, including the latest accepted revision, the exact latest event for replay comparison, optional stable source identity, and an optional active trade observation. A cancelled record remains as a tombstone; it is not removed from identity history.
- Maintain a source-identity index and an ordered `(timestamp, sequence)` index for active trades. The order index is updated transactionally on insert, correction, and cancellation, so intermediate order-key conflicts are detected at the exact event that introduces them. A `(TradeSourceId, ExternalTradeId)` pair can map to at most one canonical trade ID inside a ledger. A source identity attached to a canonical ID is immutable once established; a later event may omit it, but may not replace it. A previously absent source identity may be established by a later event if it is not already mapped.
- Require the first `New` event for an unknown identity to use revision one. An exact replay of the latest event is idempotent. Reusing the current revision with different content is a conflict; lower revisions are stale.
- Require `Corrected` and `Cancelled` to refer to an existing identity and carry a strictly greater revision. Revision gaps are allowed. A correction replaces the complete active observation and may change its order key. A cancelled identity is terminal: later corrections are rejected; a later cancellation revision may advance its tombstone revision.
- Reject a later `New` for an identity already present, except an exact replay of the latest `New` event. A cancelled identity is never reactivated under the same canonical ID; a reprint must use a new canonical ID.
- Apply each event transactionally. Validate revision/lifecycle/source constraints, derive the prospective active trades, reject duplicate `(timestamp, sequence)` keys, and build a valid `MarketTradeSeries` before committing ledger records, source index, and series together. On any error, all observable state remains unchanged.
- Expose the previous and current active observation in the update result so callers can identify the old and new order keys affected by a correction. A duplicate replay reports `Duplicate` and does not mutate state.
- Keep event ingestion order deterministic: replay the same normalized event sequence into an empty ledger and it produces the same active series and lifecycle records. The ledger does not sort or reorder incoming revisions on behalf of adapters.
- Keep this component in-memory and synchronous. Persistence, cross-instrument transactions, provider event-ID deduplication, automatic ID allocation, bar recomputation in this ledger, and concurrent mutation are out of scope. A separate `MarketTradeProjection` composes the ledger with a transactional OHLCV materialization under ADR-0021. Callers serialize access to a ledger instance.
- Do not add dependencies or change the append-only streaming aggregator.

## Consequences

- Active trades and lifecycle history are updated as one atomic operation.
- Corrections that move timestamps/sequences are reflected in the ordered series; collisions fail without partial mutation.
- Cancelled trades disappear from the active series while their tombstones prevent stale replay or accidental resurrection.
- Exact duplicate events can be safely replayed. Stale and conflicting revisions are distinguishable errors.
- A single accepted event currently costs O(n) because the ledger stages copies of its identity/source/order indexes and materializes the active series before commit. `replay` validates a whole event batch against staged indexes and materializes the series once, giving O(n log n) index updates for n events. This is a correctness-first baseline; snapshots or further incremental optimization require profiling.
- The resulting series is suitable as input to batch aggregation. The existing append-only stream aggregator is not modified; callers may use `MarketTradeProjection` (ADR-0021) to rebuild the complete bar materialization transactionally after lifecycle changes.

## Validation

Tests cover initial insertion, exact duplicate replay, batch replay equivalence and atomic rollback, intermediate order-key conflicts, stale and conflicting revisions, revision gaps, unknown identities, source identity collisions/immutability, corrections that move order keys, cancellation tombstones, terminal cancellation, and transactional rollback. Workspace CI validates formatting, linting, compilation, tests, and documentation on Linux; local validation also checks the declared MSRV.
