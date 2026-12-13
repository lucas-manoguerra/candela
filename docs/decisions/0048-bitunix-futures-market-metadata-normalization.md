# ADR-0048: Bitunix futures market metadata normalization

- Status: Accepted
- Date: 2026-12-09
- Decision owners: Candela engineering

## Context

Bitunix exposes futures trading-pair metadata through
`GET /api/v1/futures/market/trading_pairs`. The response documents minimum
opening volume and maximum limit/market order volumes in base currency. It
also includes base/quote decimal-place precision, leverage bounds/default,
price offsets, price-protection scope, API support, funding-rate bounds,
symbol lifecycle, and launch/delist timestamps.

The endpoint does not expose a contract multiplier or explicit margin/settlement
asset. `defaultMarginMode` is inconsistently described as a string but shown as
an integer in the example. Precision fields are maximum decimal-place counts,
not explicit increments.

## Decision

Add an isolated `candela_ingestion::providers::bitunix::futures` parser.

- Preserve the exact provider symbol and base/quote tickers.
- Parse minimum and maximum order volumes as base-currency quantities, as
  explicitly documented by Bitunix.
- Preserve base/quote precision as decimal-place counts; do not synthesize
  price ticks or quantity steps.
- Preserve price offsets and protection scope as exact decimals without
  imposing additional interpretation.
- Preserve leverage minimum, maximum, and default separately, validating
  positive values and a consistent range. Default leverage is not account state.
- Preserve default margin mode as raw scalar text because the API's encoding
  is inconsistent; do not map numeric values to Cross/Isolated by guesswork.
- Keep API trading support independent from the exchange symbol trading status.
- Map OPEN to Trading, CANCEL_ONLY and STOP to Suspended, and unknown statuses
  to Unknown.
- Convert launch/delist Unix-millisecond timestamps to exact UTC instants.
- Preserve signed funding-rate bounds and provider response order.

No contract multiplier, margin currency, or settlement asset is fabricated.
No transport, authentication, WebSocket, order placement, or canonical
identity resolution is introduced. No new dependency is required.

## Consequences

The adapter exposes the documented base-currency order quantity semantics and
market controls while leaving unavailable contract economics explicit. A
separate position-tier parser will model maintenance-margin tiers independently.
