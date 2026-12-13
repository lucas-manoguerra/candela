# ADR-0053: Bybit V5 Options Metadata Normalization

- **Status:** Accepted
- **Date:** 2026-12-09
- **Scope:** `candela-ingestion` provider metadata parsing

## Context

Bybit V5 exposes Options instrument specifications through `GET /v5/market/instruments-info?category=option`. Unlike Linear and Inverse, Options expose a Call/Put classification, an expiry timestamp, a strike encoded in the provider symbol, and a smaller set of price and quantity constraints. Option quantity is denominated in the underlying asset, not in USD contracts.

The endpoint supports cursor pagination. Its response does not expose a dedicated strike-price field; the strike is encoded in recognized option symbol formats.

## Decision

Implement a dedicated single-page normalizer in `providers::bybit::option`.

- Validate API success and require response category `option`; preserve `nextPageCursor` verbatim for caller-owned pagination.
- Preserve provider response order and reject duplicate symbols and duplicate provider symbol IDs when present. `symbolId` is treated as optional and its value is retained when supplied.
- Preserve raw `optionsType` and normalize documented `Call` and `Put` values. Unknown future values remain `Unknown`.
- Parse strike price from the third dash-separated symbol segment only when the symbol contains a recognized `C` or `P` option marker. Validate that the marker agrees with the documented `optionsType`; otherwise reject the inconsistent record. If the symbol format is not recognized, preserve the complete symbol and expose no normalized strike rather than guessing.
- Use the explicit `deliveryTime` Unix-millisecond timestamp as the expiry instant. Do not derive the exact expiry instant from the date text embedded in the symbol.
- Preserve base, quote and explicit settlement tickers independently, plus launch time, delivery fee rate, display name and raw provider status.
- Model order quantity as `OrderQuantityUnit::BaseAsset`. Bybit's Options quantity limits are expressed in underlying units (for example BTC or ETH); do not model them as one-USD contracts or infer a contract multiplier.
- Reuse the shared exact price and native-quantity filter types and common JSON parsing/error primitives. Keep Options-specific parser and public type names.
- Map `PreLaunch` to `PreLaunch`, `Trading` to `Trading`, delivery/settlement states conservatively to `Suspended`, `Closed` to `Delisted`, and unknown values to `Unknown`, while retaining the raw status.
- Do not implement HTTP, authentication, WebSocket feeds, automatic pagination, canonical identity resolution or new dependencies.

## Consequences

The adapter exposes one loss-aware page at a time. Callers own pagination and market reconciliation. Strike metadata is available for recognized Bybit symbol formats, while unknown formats remain losslessly represented by the provider symbol. Order quantity constraints are explicitly interpreted in the base asset's units.

## Validation

Fixture-backed tests cover pagination, response ordering, Call/Put classification, recognized and legacy symbol formats, strike consistency, expiry timestamps, settlement metadata, exact price and quantity constraints, base-asset quantity denomination, pre-launch status, unknown option types, malformed metadata and duplicate identities.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Introduction to Bybit Options](https://www.bybit.com/en/help-center/article/Introduction-to-Bybit-Options)
- [FAQ — Bybit Options](https://www.bybit.com/en/help-center/article/FAQ-Options-Trading)
- [Bybit V5 Place Order](https://bybit-exchange.github.io/docs/v5/order/create-order)
