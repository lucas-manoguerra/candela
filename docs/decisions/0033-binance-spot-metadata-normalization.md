# ADR-0033: Binance Spot metadata normalization boundary

- Status: Accepted
- Date: 2026-12-08

## Context

The initial ingestion coordinator accepts canonical domain identities. Binance Spot `exchangeInfo` exposes exchange symbols and asset ticker codes, but not Candela's stable `AssetId` or `InstrumentId`. The endpoint also reports order constraints with semantics that are not all represented by the current generic domain trading-rules snapshot.

## Decision

- Add a Binance Spot `exchangeInfo` parser inside `candela-ingestion`, isolated under `providers::binance::spot`.
- Parse exact decimal strings into the domain's decimal value types; never derive tick/step sizes from precision fields.
- Parse `PRICE_FILTER` and `LOT_SIZE` when present, representing absent filters explicitly instead of rejecting a valid response; reject duplicate recognized filters and duplicate symbols. Preserve optional `MARKET_LOT_SIZE`, `MIN_NOTIONAL`, and `NOTIONAL` semantics.
- Preserve the raw Binance status and map only known states. Unknown states map to `TradingStatus::Unknown`; statuses that do not permit opening new orders and disabled Spot permission map conservatively to `Suspended`.
- Keep canonical identity resolution outside this adapter. Do not manufacture cross-exchange asset or instrument IDs from ticker strings, and do not invent asset display names that the endpoint does not provide.
- Keep `MIN_NOTIONAL`/`NOTIONAL` market applicability and maximum thresholds in Binance-specific metadata instead of collapsing them into the current domain-wide minimum-notional field.
- Add `serde_json` as the only new direct dependency for robust JSON parsing; no HTTP client, SDK, async runtime, or WebSocket dependency is introduced.

## Consequences

- Binance Spot metadata can be parsed and validated independently of transport and identity resolution.
- Exact tick/step and notional semantics remain available to later adapter/application stages.
- The parser does not yet create `DiscoveredInstrument` values; an explicit canonical identity/reference-data resolution boundary is required before applying the records to `MarketCatalog`.
- Futures and USD-M/COIN-M derivatives remain separate adapters because their contract and quantity semantics differ.

## References

- Binance Spot REST `exchangeInfo`: https://developers.binance.com/docs/binance-spot-api-docs/rest-api/general-endpoints#exchange-information
- Binance Spot filters: https://github.com/binance/binance-spot-api-docs/blob/master/filters.md

## Validation

Fixtures cover exact decimal parsing, optional filter presence, standard and market lot-size distinctions, both notional filter shapes, conservative status mapping, duplicate filters, and duplicate symbols.
