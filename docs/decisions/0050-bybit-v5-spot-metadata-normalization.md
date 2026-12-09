# ADR-0050: Bybit V5 Spot Metadata Normalization

- **Status:** Accepted
- **Date:** 2026-12-09
- **Scope:** `candela-ingestion` provider metadata parsing

## Context

Bybit V5 exposes Spot instrument specifications through `GET /v5/market/instruments-info?category=spot`. The response contains exchange-assigned symbol IDs, asset tickers, account-mode-specific margin capability, Spot order constraints, and price-limit risk parameters. The endpoint documentation explicitly states that Spot does not support pagination.

## Decision

Implement an isolated JSON normalizer in `providers::bybit::spot`.

- Validate the API response code and require the returned category to be `spot`.
- Preserve provider response order and reject duplicate symbols or duplicate provider symbol IDs.
- Retain Bybit's `symbolId` as provider identity; do not treat it as a Candela canonical ID.
- Preserve base/quote tickers, `symbolType`, deprecated `innovation`, raw status, raw `marginTrading`, and `stTag`.
- Normalize known lifecycle states conservatively; retain the original provider status and map unknown states to `Unknown`.
- Preserve `xstockMultiplier` as an exact positive decimal without applying its documented price/quantity conversion in the metadata parser.
- Normalize `priceFilter.tickSize` as a positive exact `PriceIncrement`.
- Preserve base/quote precision values as exact decimal text rather than interpreting them as decimal-place counts or synthesizing trading increments.
- Keep deprecated `minOrderQty`, `maxOrderQty`, and `maxOrderAmt` separately from current order limits.
- Preserve `minOrderAmt` and deprecated `maxOrderAmt` as exact `Notional` values without assigning a denomination not explicit in the API schema.
- Keep limit, market, and post-only maximum quantities separate.
- Preserve price-limit ratios as exact decimal text.
- Do not issue HTTP requests, follow cursors, resolve canonical identities, or add dependencies.

The parser retains an unexpected `nextPageCursor` if present for forward compatibility, but does not implement pagination because the Spot endpoint does not support it.

## Consequences

The parser provides loss-aware metadata for later application-owned reconciliation and trading-rule construction. It intentionally does not determine whether margin borrowing is currently available, apply XStocks conversions, infer notional denomination, or assign canonical asset/instrument IDs. The separate Bybit Linear, Inverse, and Options adapters must model their distinct schemas and pagination behavior independently.

## Validation

The fixture and integration tests cover the documented Spot response shape, exact decimal constraints, raw capability fields, XStocks multiplier retention, unknown status handling, optional filters, duplicate identity rejection, API errors, and malformed constraints.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Bybit V5 API Explorer](https://bybit-exchange.github.io/docs/api-explorer/v5/market/instrument)
