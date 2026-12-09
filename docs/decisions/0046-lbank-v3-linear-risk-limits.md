# ADR-0046: LBank API V3 Linear risk-limit tiers

- Status: Accepted
- Date: 2026-12-09
- Decision owners: Candela engineering

## Context

LBank API V3 exposes Linear futures risk tiers through
`POST /api/v3/market/risk-limit`. The response contains a list of symbol-scoped
risk levels, maintenance margin ratios, initial margin rates, maximum leverage,
and maintenance-margin deductions.

The public schema does not specify the denomination of `riskLimitValue` or
`mmDeduction`. Risk tier IDs are only unique within their symbol context.

## Decision

Add a separate `candela_ingestion::providers::lbank::risk_limits` parser.

- Require response code 200 and the `data.list` collection.
- Preserve provider tier IDs and associate them with the exact returned symbol.
- Reject duplicate `(symbol, tier ID)` pairs without losing valid tiers.
- Parse risk limit and maintenance deduction as exact non-negative notionals,
  without assigning an unsupported currency denomination.
- Parse maintenance margin, initial margin, and maximum leverage as exact
  positive decimal values; do not narrow leverage to an integer.
- Preserve provider response order.

Risk tiers remain separate from instrument listings and versioned trading
rules. This parser does not infer order quantity units, contract size, or
canonical derivative identity.

No transport, request timestamp generation, authentication, WebSocket,
order placement, or new dependency is introduced.

## Consequences

Candela can retain exchange-defined risk-tier economics without coupling them
to user-specific leverage settings or fabricating a denomination. The
normalizer is independent from the instrument metadata parser and can be
updated if LBank extends its risk-tier schema.
