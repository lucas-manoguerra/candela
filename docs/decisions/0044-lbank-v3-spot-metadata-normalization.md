# ADR-0044: LBank API V3 Spot metadata normalization

- Status: Accepted
- Date: 2026-12-09
- Decision owners: Candela engineering

## Context

LBank API V3 exposes Spot and Linear instrument metadata through
`POST /api/v3/market/symbols`, selected by the request's `category`.
The response contains a `data.list` collection. V3 is the target integration;
the V2 API is scheduled for retirement in January 2027.

The published schema defines `quantityPrecision` as a decimal increment.
It describes `pricePrecision` only as price precision, so this adapter must
not silently treat it as a price tick. The API also does not explicitly state
the denomination of `minOrderAmount` / `maxOrderAmount`.

## Decision

Add an isolated `candela_ingestion::providers::lbank::spot` parser for the
V3 Spot response.

- Require response code 200 and the `data.list` collection.
- Validate the documented lower-case `base_quote` Spot symbol against
  explicit `baseCoin` and `quoteCoin` fields; preserve the exact symbol.
- Map `minOrderQty` and optional `maxOrderQty` to exact volume values.
- Map `quantityPrecision` to a positive quantity increment because LBank
  explicitly documents it as a decimal increment.
- Preserve `pricePrecision` as an exact decimal precision value. Do not
  manufacture a `PriceIncrement` from a field not documented as a tick size.
- Preserve minimum and optional maximum order amounts as exact notional
  numbers without asserting a currency denomination absent from the schema.
- Preserve raw status, state, signed fee rates (including possible maker rebates), side-specific price ratios, and optional next status-change time.
- Preserve zero-valued optional maximums as explicit zero values; only absent, null, or empty fields become `None`.
- Normalize only `status=online,state=1` as Trading. Offline or halted
  instruments become Suspended; unknown combinations remain Unknown.
- Preserve provider response order and reject duplicate symbols.

The parser does not generate the required request timestamp, perform HTTP
requests, authenticate, subscribe to WebSockets, place orders, or resolve
canonical asset/instrument identities.

No new dependency is required; the existing `serde_json` dependency is reused.

## Consequences

The normalizer exposes the documented exact quantity increment and avoids
inventing a price tick or order-amount denomination. A later adapter layer can
combine this metadata with separately verified venue semantics without
changing the provider parser's raw facts.
