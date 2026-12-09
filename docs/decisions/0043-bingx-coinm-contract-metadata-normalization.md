# ADR-0043: BingX Coin-M contract metadata normalization

- Status: Accepted
- Date: 2026-12-09
- Decision owners: Candela engineering

## Context

BingX exposes Coin-M perpetual contract specifications through
`GET /openApi/cswap/v1/market/contracts`. This is a distinct market family
from USDⓢ-M and uses inverse, coin-margined contracts. Its public schema is
small and does not expose a contract multiplier, margin asset field, or
quantity step size.

The documented symbol format is `BASE-USD`. The API exposes price precision,
`minTickSize`, `minTradeValue`, `minQty`, numeric status, and listing time.
BingX documents `minQty` in contracts and the two minimum-value fields in USD.
The Coin-M market documentation identifies the base asset as the settlement
asset.

## Decision

Add an isolated `candela_ingestion::providers::bingx::coinm` parser for the
contract-information response.

- Parse and validate the documented `BASE-USD` symbol shape. Derive base and
  USD quote tickers from that exact format; identify the base asset as the
  settlement asset according to BingX Coin-M semantics.
- Preserve `pricePrecision` as decimal-place metadata. It is not converted
  into a price increment.
- Preserve `minTickSize` as a USD-denominated minimum contract value, not as
  a price tick. Preserve `minTradeValue` as a separate USD notional.
- Represent `minQty` as a minimum quantity measured in contracts.
- Preserve the original numeric status. Only documented status `1` maps to
  `Trading`; undocumented values remain `Unknown`.
- Convert a positive `timeOnline` Unix-millisecond value to the domain UTC
  timestamp. Zero or absent values mean no listing timestamp.
- Reject duplicate symbols, malformed symbols, invalid decimals, and
  negative timestamps. Preserve response order.

No contract size, quantity increment, price increment, margin mode, or
canonical identity is fabricated. No transport, request timestamp generation,
authentication, WebSocket, or trading functionality is introduced.

## Consequences

The parser provides safe, correctly denominated minimum constraints while
leaving unavailable contract economics explicit. Canonical derivative identity
cannot be completed from this endpoint alone because no positive per-contract
size or explicit margin metadata is supplied. A separate provider endpoint or
verified source is required before such identity can be registered.

No new dependency is required; the existing `serde_json` dependency is reused.
