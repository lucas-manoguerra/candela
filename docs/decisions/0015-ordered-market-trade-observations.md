# ADR-0015: Ordered market trade observations

- Status: Accepted
- Date: 2026-12-08

## Context

The next OHLCV aggregation layer needs normalized trade observations with exact price/volume values and deterministic event order. Multiple trades can share the same nanosecond timestamp; timestamp alone is therefore insufficient to determine which trade contributes to a bar's open and close.

`MarketBarSeries` already establishes ordered collection behavior for bars. Repeating its vector update algorithms for trades would create unnecessary divergence, while coupling the domain to provider-specific event IDs or feed sequence types would leak integration details.

## Decision

- Add `MarketTrade` with an absolute `MarketTimestamp`, exact `Price`, non-negative `Volume`, and a `TradeSequence` tie-breaker.
- `TradeSequence` is a stable per-instrument ordering value supplied by the normalization/ingestion boundary. Use a provider sequence when its semantics are suitable; otherwise assign a stable adapter sequence. Replays must preserve the sequence for deterministic results.
- Order trades lexicographically by `(timestamp, sequence)`. The sequence determines order only when timestamps are equal; values may repeat at different timestamps. The pair must be unique within a series.
- Add `MarketTradeSeries`, bound to one `InstrumentId` but not to a `Timeframe`; raw trades are the source observations from which multiple timeframes may be aggregated.
- Reuse a private generic ordered-vector helper for transactional bulk replacement, latest append/replacement, and historical insertion/replacement. Keep domain-specific validation and public error/outcome types in the series wrappers.
- Require strictly increasing unique order keys for complete dataset replacement. `update_latest` appends newer keys, replaces an equal latest key, and rejects older keys. `update_historical` supports backfill/correction by key and preserves order.
- Keep provider IDs, trade conditions, aggressor side, cancellations, and correction protocols outside this primitive until a concrete feed-normalization contract requires them.
- Do not aggregate trades, apply session filters, fill gaps, or create OHLCV bars in `MarketTradeSeries`.
- Do not add dependencies.

## Consequences

- Trades sharing a timestamp have deterministic open/close ordering when the ingestion boundary supplies stable sequence values.
- Raw trade history is independent of any chart timeframe and can feed multiple aggregators.
- Latest updates are amortized O(1); historical insertion uses O(log n) search plus O(n) vector movement.
- The generic ordered-vector helper keeps bar and trade collection semantics consistent without exposing a generic collection abstraction publicly.
- Trade cancellation/retraction and feed-specific conditions remain explicit future extensions rather than guessed behavior.

## Validation

Unit and integration tests cover exact trade values, equal-timestamp sequence ordering, latest replacement, older live-update rejection, historical insertion/replacement, transactional bulk replacement, and instrument identity preservation.
