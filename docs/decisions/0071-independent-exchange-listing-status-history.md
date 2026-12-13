# ADR-0071: Independent exchange listing status history

- Status: Accepted
- Date: 2026-12-09

## Context

The domain currently stores normalized trading status inside `InstrumentTradingRules`. Several exchange metadata endpoints expose a reliable listing status but do not expose enough exact price/quantity increment data to construct generic trading rules. Their discovery adapters therefore cannot publish a known lifecycle state without fabricating unrelated rule values.

## Decision

- Add `ListingStatusSnapshot` as an immutable observation associated with one exact `InstrumentListing`.
- Retain listing status history independently in `MarketCatalog`; do not require a trading-rules snapshot to publish status.
- Reuse the existing normalized `TradingStatus` vocabulary so status semantics do not fork.
- Order observations by `MarketTimestamp`. An exact replay at the same timestamp is idempotent; different content at the same timestamp is a conflict; older observations are rejected.
- Require the exact listing to be registered before accepting a status observation.
- Allow `DiscoveredInstrument` to carry an optional status snapshot independently of optional trading rules. The discovery batch validates that the status belongs to its record and applies it within the existing staged atomic transaction.
- Keep status observations and rule revisions independent: their histories describe different facts and may advance separately.

## Consequences

- Providers can report known trading status even when generic tick/step rules cannot be safely normalized.
- BingX Spot, USD-M, and Coin-M discovery adapters attach their normalized status independently; the derivative adapters require an explicit observation timestamp from the caller.
- LBank Spot and Linear discovery adapters also publish their normalized status independently, using an explicit caller-supplied observation timestamp.
- Bitunix Spot and Futures discovery adapters publish their normalized status independently, also using an explicit caller-supplied observation timestamp.
- Bybit Spot, Linear, Inverse, and Options discovery adapters publish their normalized statuses independently, using the caller-supplied observation timestamp already shared with rules snapshots where available.
- Binance Spot, USD-M, and COIN-M discovery adapters publish their normalized statuses independently using their existing caller-supplied observation timestamp.
- OKX Spot and SWAP/FUTURES discovery adapters publish normalized statuses independently using their existing caller-supplied observation timestamp.
- Existing `DiscoveredInstrument::new` callers remain source-compatible; status is attached with an explicit builder method.
- Existing rule history and its revision contract remain unchanged.
- This change does not infer delisting from a missing listing. Snapshot scope, pagination completeness, and safe absence reconciliation remain separate work.
- Persistence of listing status history remains future work.

## Validation

Tests cover independent status history without rules, exact replay, timestamp conflict, stale observations, unknown listings, and atomic discovery-batch integration.
