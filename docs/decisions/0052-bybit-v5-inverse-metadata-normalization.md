# ADR-0052: Bybit V5 Inverse Contract Metadata Normalization

- **Status:** Accepted
- **Date:** 2026-12-09
- **Scope:** `candela-ingestion` provider metadata parsing

## Context

Bybit V5 exposes Linear and Inverse contract specifications through `GET /v5/market/instruments-info`, differentiated by the required `category` parameter. Inverse contracts have distinct quantity and settlement semantics: order quantity is denominated in USD, while contract value, margin and P&L settle in the underlying asset. Inverse perpetuals have no scheduled expiry; inverse expiry contracts have a delivery instant.

The Linear and Inverse response structures share a substantial subset of metadata and nested filters. Duplicating the JSON parsing, filter validation, pre-listing phases and error model would allow category implementations to drift.

## Decision

Implement a dedicated single-page normalizer in `providers::bybit::inverse`, while extracting category-independent contract parsing primitives shared with the existing Linear normalizer.

- Validate API success and require response category `inverse`; preserve `nextPageCursor` verbatim for caller-owned pagination.
- Preserve response order and reject duplicate symbols and duplicate provider symbol IDs when present.
- Preserve raw contract type and status. Map `InversePerpetual` to perpetual; map `InverseFutures` to dated future only when a non-zero delivery time is present. A missing/zero delivery time on a declared dated future is rejected. Unknown contract types remain `Unknown` and never receive fabricated expiry semantics.
- For inverse perpetuals, preserve raw delivery-time text; a non-zero value is treated as a delisting instant, not expiry.
- Parse launch and non-zero delivery timestamps from Unix milliseconds into exact UTC `MarketTimestamp` values.
- Preserve base, quote and explicit settlement tickers independently. Do not infer settlement or margin denomination when the provider omits it.
- Model inverse order quantity explicitly as `OrderQuantityUnit::Contracts(ContractSize(1 USD))`. Bybit documents inverse order quantity in USD and one contract as USD 1. Keep all minimums, maximums and increments in the provider's quantity unit.
- Normalize positive leverage, price-tick and quantity-step constraints with exact decimal domain types. Preserve minimum notional without assigning an undocumented denomination.
- Preserve deprecated post-only maximum quantity separately from current limit and market maximum quantities.
- Preserve funding interval, funding-rate bounds, delivery fee, unified-margin capability, copy-trading state, display metadata, market region, underlying ticker, tags, withdrawal restriction and price-limit ratios when supplied.
- Preserve pre-listing auction phases, open-ended phase end times, auction fee rates and skip-call-auction metadata as a separate nested structure.
- Map `PendingOpen` conservatively to `PreLaunch`; preserve raw provider state and map unknown states to `Unknown`.
- Share category-independent JSON parsing helpers, filter value types, pre-listing structures and parse errors with Linear. Keep category-specific public type aliases and separate parser entry points.
- Do not implement HTTP, authentication, WebSocket feeds, automatic pagination, canonical identity resolution or new dependencies.

## Consequences

The adapter exposes one loss-aware page at a time. Callers own pagination and market reconciliation. Quantity constraints have an explicit USD contract denomination, preventing accidental interpretation as base-asset volume. Settlement remains a provider-supplied attribute. Shared parsing primitives reduce duplicated validation logic between Linear and Inverse without coupling their category-specific parser APIs.

## Validation

Fixture-backed tests cover perpetual and dated-futures lifecycle handling, inverse USD quantity denomination, settlement ticker preservation, exact trading constraints, cursor retention, funding and capability metadata, pre-market auction phases, API errors, category validation, duplicate identity, unknown contract types and invalid expiry.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Bybit Inverse Perpetual and Expiry Contracts](https://www.bybit.com/en/help-center/article/Introduction-to-Inverse-Contract)
- [Bybit Order Cost and Order Quantity Units](https://www.bybit-global.com/help-center/article/Order-Cost-USDT-Contract)
