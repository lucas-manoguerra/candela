# ADR-0064: BingX Spot Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

BingX Spot metadata exposes an exact provider symbol in BASE-QUOTE form, price and base-quantity increments, minimum quantity, minimum and maximum notional, maximum quantity, numeric status, and optional side-specific API permissions.

The provider parser intentionally retains base and quote segments as opaque strings rather than forcing them into canonical AssetCode values. Some provider ticker segments may not satisfy Candela's canonical ticker rules (for example, a prefixed asset code). The generic rules model can represent price/quantity increments, minimum quantity, minimum notional, and one normalized trading status, but not side-specific permissions or provider maximums.

## Decision

Add a provider-specific adapter that:

- Uses the parser's exact base and quote ticker segments only as exchange-scoped BingX asset references. It never converts them into canonical AssetCode values or infers canonical identity from ticker equality.
- Requires explicit BingX bindings for both asset references and resolves the canonical instrument only through the registered ordered base/quote AssetId pair.
- Creates a BingX Spot listing with the exact provider symbol.
- Creates generic rules from the exact price tick, base-asset quantity step, minimum base quantity, minimum notional denominated in the resolved canonical quote asset, and normalized provider status.
- Keeps maximum base quantity, maximum notional, raw maximum market notional, and side-specific buy/sell API permissions in the normalized provider model.
- Does not promote unknown numeric provider status values to tradable.
- Returns a discovery record; atomic application remains the responsibility of MarketDiscoveryBatch.

## Consequences

BingX symbols can resolve even when a provider ticker segment is not a valid canonical AssetCode, provided an explicit exchange-reference binding exists. Minimum notional is represented with its quote-asset denomination. Provider maximums and buy/sell permissions retain their exact semantics outside generic rules. Missing bindings and unregistered canonical pairs fail explicitly.

## References

- [BingX Spot API: Query Trading Pairs](https://bingx-api.github.io/docs/#/en-us/spot/market-api.html#Query%20Trading%20Pairs)
- [ADR-0035: Canonical Spot Instrument Identity](0035-canonical-spot-instrument-identity.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
- [ADR-0032: Atomic Provider-Neutral Market Discovery](0032-atomic-provider-neutral-market-discovery.md)
