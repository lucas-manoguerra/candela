# ADR-0062: OKX Spot Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

OKX API v5 Spot instrument metadata is normalized independently from canonical asset and instrument identity. The provider exposes exact `instId`, base/quote currencies, price tick, base-asset lot increment and minimum quantity, state, rule type, and several order-type-specific maximum quantity/notional constraints.

The generic trading-rules model represents price and quantity increments, a minimum quantity, minimum notional, and normalized status. It does not represent provider-specific maximums split by limit/market order type.

## Decision

Add a provider-specific adapter that:

- Resolves base and quote assets only through explicit OKX `ExchangeAssetReference` bindings.
- Resolves the canonical instrument only through the registered ordered `(base AssetId, quote AssetId)` Spot identity.
- Creates an OKX Spot listing using the exact provider `instId` and `MarketProduct::Spot`.
- Returns the existing canonical instrument and referenced canonical assets as a `DiscoveredInstrument`.
- Creates a generic rules snapshot from the normalized price tick, base-asset quantity step, minimum base quantity, and conservative provider status.
- Preserves `ruleType` and raw provider state in the normalized provider model; they are not used to invent a different canonical product.
- Does not project `maxLmtSz`, `maxMktSz`, `maxLmtAmt`, or `maxMktAmt` into generic rules. Their order-type and denomination distinctions remain provider-specific.
- Leaves application and atomicity to `MarketDiscoveryBatch`.

## Consequences

OKX Spot symbols resolve to canonical ordered asset pairs without ticker fallback or generated IDs. Exact base-asset increments and minimum quantities become available to generic consumers. Pre-open and unknown states remain conservative in the trading-rules snapshot. Provider maximum order limits remain available without losing their order-type or denomination semantics.

## References

- [OKX API v5: Get instruments](https://www.okx.com/docs-v5/en/#public-data-rest-api-get-instruments)
- [ADR-0035: Canonical Spot Instrument Identity](0035-canonical-spot-instrument-identity.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
- [ADR-0032: Atomic Provider-Neutral Market Discovery](0032-atomic-provider-neutral-market-discovery.md)
