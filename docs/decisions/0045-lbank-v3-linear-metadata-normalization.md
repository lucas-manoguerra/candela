# ADR-0045: LBank API V3 Linear metadata normalization

- Status: Accepted
- Date: 2026-12-09
- Decision owners: Candela engineering

## Context

LBank API V3 uses `POST /api/v3/market/symbols` with `category=linear` for
Linear futures metadata. The endpoint returns the same broad metadata shape as
Spot but uses concatenated symbols such as `BTCUSDT`. The separate
`POST /api/v3/market/risk-limit` endpoint exposes risk tiers, margin ratios,
and maximum leverage.

The public instrument schema calls `minOrderQty` and `maxOrderQty` order
quantities but does not explicitly declare whether their units are base asset
or contract count. The order API's Linear examples use decimal quantities but
do not establish a universal unit rule. The denomination of `minOrderAmount`
is also unspecified. `quantityPrecision` is explicitly a decimal increment;
`pricePrecision` is only described as price precision.

## Decision

Add an isolated `candela_ingestion::providers::lbank::linear` parser for the
V3 Linear instrument response.

- Require response code 200 and the `data.list` collection.
- Validate concatenated `baseCoin + quoteCoin` symbols against the explicit
  asset fields and preserve the exact provider symbol.
- Preserve minimum/maximum quantity values in a provider-native quantity
  representation without asserting base-asset or contract-count semantics.
- Map `quantityPrecision` to a positive quantity increment.
- Preserve `pricePrecision` as a positive exact decimal value; do not invent a
  price tick.
- Preserve `minOrderAmount` as an exact notional value without assigning a
  denomination absent from the instrument schema.
- Preserve raw lifecycle state, signed fee rates, side-specific price ratios,
  and next status-change time.
- Normalize only `status=online,state=1` as Trading. Offline or halted
  instruments become Suspended; unknown combinations remain Unknown.
- Preserve response order and reject duplicate symbols.

The risk-limit endpoint is intentionally not folded into this parser. Its
risk-tier records are a separate data model and will be normalized separately
once their tier semantics and denomination are fully modeled.

No transport, request timestamp generation, authentication, WebSocket,
order placement, or canonical identity resolution is introduced.
No new dependency is required.

## Consequences

The adapter can expose Linear listing metadata without silently choosing
quantity units, margin denomination, or a contract multiplier. Risk limits
remain independently versionable and queryable.
