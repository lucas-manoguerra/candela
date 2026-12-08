# ADR-0021: Transactional correction-aware OHLCV projection

- Status: Accepted
- Date: 2026-12-08

## Context

ADR-0020 makes the canonical trade lifecycle ledger transactional, but its derived active trade series is not yet reflected in OHLCV bars. Rebuilding bars after committing a correction is unsafe: aggregation can fail (for example, because a trade is outside configured sessions or exact volume overflows), leaving the ledger newer than the visible bars. Corrections can also move trades between buckets, and cancellations can make a bucket empty.

## Decision

- Introduce an instrument-scoped `MarketTradeProjection` that owns a `MarketTradeLedger`, a `MarketCalendar`, a `Timeframe`, an explicit `OutOfSessionTradePolicy`, and its materialized `MarketBarSeries`.
- Keep the ledger private and expose read-only accessors so callers cannot bypass the consistency boundary.
- For each lifecycle event, clone the current ledger, apply the event to the staged copy, and then, if the event is newly applied, rebuild the complete candidate bar series from the staged active trades using the existing deterministic batch `MarketTradeAggregator`.
- Commit the staged ledger and candidate bars only after both lifecycle validation and aggregation succeed. Any error leaves both previously published views unchanged.
- Exact duplicate lifecycle replays return the ledger's duplicate disposition without needlessly rebuilding bars.
- Require the out-of-session policy explicitly at construction. `Ignore` keeps out-of-session executions in the authoritative ledger but excludes them from the bar projection; `Reject` makes such an event fail the whole projection transaction.
- Keep the existing append-only stream aggregator unchanged. This projection is synchronous, in-memory, batch-recomputed on each accepted lifecycle event, and does not claim persistence or concurrent mutation support.
- Do not optimize to affected buckets until profiling demonstrates that full recomputation is a bottleneck and a separate design preserves the same atomicity guarantees.

## Consequences

- Trade lifecycle state and its OHLCV materialization are published atomically from the projection API.
- Corrections naturally remove old-bucket contributions and add new-bucket contributions; cancellations remove their contribution and empty bars disappear because the projection is rebuilt from active trades.
- Aggregation errors cannot leave stale bars paired with a committed correction.
- Recomputing the full series is intentionally correctness-first and costs O(n log n) ledger staging plus O(n) aggregation per accepted event. This is unsuitable as an unmeasured high-throughput persistence strategy.
- Consumers needing append-only low-latency updates may continue using the separate stream aggregator; it does not support corrections.

## Validation

Integration tests cover new trades, correction across buckets, cancellation and empty-bucket removal, out-of-session and volume-overflow rollback, duplicate replay, and explicit out-of-session ignore behavior.
