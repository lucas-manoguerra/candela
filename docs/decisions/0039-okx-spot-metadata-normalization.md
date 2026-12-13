# ADR-0039: OKX Spot metadata normalization

- Status: Accepted
- Date: 2026-12-08

## Context

OKX API v5 exposes Spot instrument metadata through the public `GET /api/v5/public/instruments?instType=SPOT` endpoint. Its quantity fields do not all share one denomination: `lotSz`, `minSz`, and `maxLmtSz` use base-asset units, while `maxMktSz` is documented in USDT. `maxLmtAmt` and `maxMktAmt` are USD-denominated amount limits. Treating these fields as interchangeable base quantities would create incorrect order constraints.

The order-placement API also has a separate `tgtCcy` setting for Spot market-order `sz`; its default differs by side. That is an order-level setting, not an instrument metadata rule, and is intentionally outside this normalizer.

## Decision

- Add an isolated OKX Spot JSON normalizer under `candela-ingestion::providers::okx::spot`.
- Validate the response-level API code and require each data entry to declare `instType = SPOT`.
- Preserve the provider instrument ID, base/quote ticker codes, raw state, and rule type. Do not derive canonical IDs from symbols or tickers.
- Parse `tickSz` as an exact positive price increment; parse `lotSz` as an exact positive base-asset quantity increment; retain `minSz` and `maxLmtSz` as base-asset quantities.
- Preserve `maxMktSz` separately as a USDT-denominated notional amount, and preserve `maxLmtAmt`/`maxMktAmt` separately as USD-denominated amounts. Empty/zero optional limits mean no supplied bound.
- Normalize documented states conservatively (`live`, `preopen`, suspended/non-tradable states, and `expired`); preserve unknown raw states and map them to `Unknown`.
- Reject duplicate instrument IDs and invalid domain values. Ignore unrelated response fields so provider additions do not break parsing.
- Keep HTTP, authentication, WebSocket, order placement, account-specific settings, and canonical identity resolution outside this module.

## Consequences

OKX Spot constraints retain their actual provider denominations and cannot be mistaken for one generic quantity unit. The normalizer introduces no new dependency and remains replaceable independently of transport and other provider adapters. Market-order `tgtCcy` semantics must be modeled at the order-submission boundary before placing OKX Spot market orders.
