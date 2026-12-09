# ADR-0051: Bybit V5 Linear Contract Metadata Normalization

- **Status:** Accepted
- **Date:** 2026-12-09
- **Scope:** `candela-ingestion` provider metadata parsing

## Context

Bybit V5 exposes Linear contract specifications through `GET /v5/market/instruments-info?category=linear`. The endpoint contains more than 500 Linear symbols, supports cursor pagination, and returns both perpetual and dated-futures lifecycle data. Pre-market instruments include a nested auction lifecycle and fee schedule.

## Decision

Implement a dedicated single-page normalizer in `providers::bybit::linear`. The caller remains responsible for issuing subsequent requests with the returned cursor.

- Validate API success and require category `linear`; require and preserve `nextPageCursor` verbatim.
- Preserve response order, reject duplicate symbols, and reject duplicate provider symbol IDs when present. `symbolId` remains optional because the published pre-market response example omits it.
- Preserve raw contract type and status. Map `LinearPerpetual` to perpetual; map `LinearFutures` to dated future only when a non-zero delivery time is present. A missing/zero delivery time on a declared dated future is rejected. Unknown contract types remain `Unknown` and never receive fabricated expiry semantics.
- For `LinearPerpetual`, a non-zero `deliveryTime` is retained as a delisting instant, not as expiry; zero is the documented no-delisting sentinel in the perpetual example. Raw delivery-time text is retained in all cases.
- Parse launch and non-zero delivery timestamps from Unix milliseconds into exact UTC `MarketTimestamp` values.
- Preserve explicit settlement coin separately. Do not infer a distinct margin asset from settlement metadata.
- Normalize positive leverage, price-tick, and quantity-step constraints with exact decimal domain types. Preserve provider-native order quantity units instead of assuming base units or contract counts.
- Preserve minimum notional as an exact value without assigning an undocumented denomination.
- Keep deprecated `postOnlyMaxOrderQty` separate from current limit and market maximum quantities.
- Preserve funding interval, funding-rate bounds, delivery fee, unified-margin capability, copy-trading state, display metadata, market region, underlying ticker, tags, withdrawal restriction, and price-limit ratios.
- Preserve pre-listing auction phases, open-ended phase end times, auction fee rates, and skip-call-auction metadata as a separate nested structure.
- Map `PendingOpen` conservatively to `PreLaunch`; preserve the raw provider state and map unknown states to `Unknown`.
- Do not implement HTTP, authentication, WebSocket feeds, automatic pagination, canonical identity resolution, or new dependencies.

## Consequences

The adapter exposes one loss-aware page at a time. The application can paginate explicitly and decide how to reconcile provider records. Contract identity remains incomplete where Bybit does not explicitly supply margin denomination or quantity units; the normalizer intentionally does not infer either. Pre-market auction phase timing remains separate from contract expiry.

## Validation

Fixture-backed tests cover perpetual and dated lifecycle handling, the perpetual delivery-time sentinel, cursor retention, exact trading constraints, provider capability fields, pre-market auction phases, open-ended phases, API errors, category validation, duplicate identity, unknown contract types, and invalid dated expiry.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Bybit V5 API Explorer](https://bybit-exchange.github.io/docs/api-explorer/v5/market/instrument)
