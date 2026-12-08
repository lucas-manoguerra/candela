# ADR-0018: Incremental fixed-interval trade aggregation

- Status: Accepted
- Date: 2026-12-08

## Context

Batch aggregation is deterministic, but a live market-data pipeline needs bounded mutable state and explicit semantics for event ordering and bar completion. The current trade model has a stable `(timestamp, sequence)` ordering key, but no provider trade identifier or correction/cancellation identity. Calendar intervals also require a separate civil-boundary finalization contract.

## Decision

- Add a separate `MarketTradeStreamAggregator`; keep `MarketTradeAggregator` immutable and batch-oriented as the reference implementation.
- The first streaming contract supports fixed elapsed intervals only and one instrument per aggregator instance. It borrows a `MarketCalendar`, owns the instrument identity, interval, out-of-session policy, last accepted order key, optional watermark, and at most one open bar accumulator.
- Input is append-only and must be strictly increasing by `(timestamp, sequence)`. Duplicate or older keys are rejected; historical insertion and corrections are not inferred.
- A trade older than the current event-time watermark is rejected. Watermarks are monotonic. A bar is finalized when its effective exclusive end is less than or equal to the watermark. The effective end is the earlier of the nominal fixed-bucket end and its resolved session end.
- A later accepted trade in a different bucket finalizes the prior bucket because the input order is strictly increasing. The update returns the finalized bar, if any, and a snapshot of the current bar, if any.
- Out-of-session handling reuses `OutOfSessionTradePolicy`. Ignored observations still advance the source order key so later input cannot move backwards.
- `finish` is an explicit end-of-stream operation that emits the remaining open bar regardless of watermark.
- Volume uses checked exact decimal addition. Failed trade updates do not mutate the open bar or accepted order key.
- No history is retained and no queue is created internally; consumers own emitted bars and snapshots.
- Defer calendar intervals, trade IDs, corrections, cancellations, replay/deduplication, late-event correction, multi-bar buffering, and provider-specific watermarks until their domain contracts are explicit.
- No new dependencies.

## Consequences

- Memory is bounded to one open accumulator and stream metadata.
- The API can publish mutable snapshots while preserving an explicit finalization signal.
- Batch and streaming OHLCV should agree for the same ordered fixed-interval input once all bars are finalized.
- A watermark is an upstream completeness assertion, not a clock read or an automatically inferred delay.
- Consumers must persist or forward finalized bars; the aggregator itself is not a storage component.

## Validation

Tests cover append order, equal-timestamp sequence ordering, bucket transitions, session-end truncation, watermark monotonicity and finalization, late-trade rejection, out-of-session policy, checked volume overflow, end-of-stream flush, bounded open state, and parity with batch aggregation.
