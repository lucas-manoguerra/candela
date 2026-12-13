# ADR-0049: Bitunix futures position tiers

- Status: Accepted
- Date: 2026-12-09
- Decision owners: Candela engineering

## Context

Bitunix exposes futures position tiers through
`GET /api/v1/futures/position/get_position_tiers`. Each record contains a
symbol, tier level, minimum/maximum position value, leverage, and maintenance
margin rate.

The API describes tier values as minimum and maximum values but does not
explicitly identify their currency denomination. Tiers are scoped by symbol.

## Decision

Add an independent `candela_ingestion::providers::bitunix::position_tiers`
parser.

- Preserve the exact symbol and positive tier level.
- Preserve minimum/maximum values as exact non-negative notionals without
  assigning an unsupported denomination.
- Preserve tier leverage as a positive integer.
- Preserve maintenance margin rate as an exact positive decimal.
- Reject reversed value bounds and duplicate (symbol, level) identities.
- Preserve provider response order.

Position tiers remain separate from trading-pair metadata and account-specific
leverage settings. They are not merged into a user account's current leverage
or margin configuration.

No transport, authentication, WebSocket, order placement, or new dependency
is introduced.

## Consequences

The risk model can use exchange-defined maintenance-margin tiers without
fabricating a currency denomination or confusing public tier ceilings with
account-level settings.
