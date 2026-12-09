# ADR-0047: Bitunix Spot pair metadata normalization

- Status: Accepted
- Date: 2026-12-09
- Decision owners: Candela engineering

## Context

Bitunix exposes Spot pair metadata through
`GET /api/spot/v1/common/coin_pair/list`. The response contains an opaque pair
ID, base and quote tickers, decimal-place precisions, minimum price/volume
values, status/display flags, an opening-time string, and an unlabeled
`precisions` array. The pair-list schema does not include a symbol field.

Bitunix Spot order and market examples use concatenated `BASEQUOTE` symbols
(for example, BTCUSDT). The `basePrecision` and `quotePrecision` fields are
decimal-place counts, not explicit increments. The public documentation does
not define the ordering/meaning of each entry in `precisions` or the unit of
`minPrice`.

## Decision

Add an isolated `candela_ingestion::providers::bitunix::spot` parser.

- Preserve the optional opaque pair ID and exact base/quote ticker strings; symbol uniqueness remains enforced even when an ID is absent.
- Derive the request symbol by concatenating base and quote, following the
  documented Bitunix Spot symbol convention. Keep this derived symbol separate
  from the opaque pair ID.
- Preserve base/quote decimal-place counts as integers; do not convert them
  into tick/step increments.
- Preserve `minPrice` as validated raw decimal text because its field
  description is ambiguous. Preserve `minVolume` as an exact volume value.
- Preserve the `precisions` array in provider order without assigning meaning
  to individual positions.
- Preserve raw display flags and opening-time text; do not assign a timezone
  to the timezone-unspecified timestamp.
- Normalize only `isOpen=1` to Trading and `isOpen=0` to Suspended. Unknown
  values remain Unknown.
- Preserve provider response order and reject duplicate pair IDs or derived
  request symbols.

No transport, authentication, WebSocket, order placement, or canonical asset
identity resolution is introduced. No new dependency is required.

## Consequences

The parser provides stable pair identity and raw precision facts without
inventing undocumented units or semantics. A future provider adapter can
enrich this data when Bitunix documents the precision array and minimum-price
denomination more explicitly.
