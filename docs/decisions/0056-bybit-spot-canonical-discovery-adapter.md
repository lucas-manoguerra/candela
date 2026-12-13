# ADR-0056: Bybit Spot Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Bybit V5 Spot metadata is normalized independently from canonical asset and instrument identity. The discovery boundary must associate an exchange symbol with an existing canonical Spot pair without deriving stable IDs or treating matching ticker strings as proof of identity.

The Spot instrument endpoint exposes a price `tickSize`, base/quote precision, quantity limits, and a minimum order amount. It does not expose a documented generic quantity increment in the normalized Spot lot-size fields. Precision values must not be reinterpreted as quantity increments, deprecated minimum quantity fields must not be used as current constraints, and minimum amount denomination must not be guessed.

## Decision

Add a provider-specific adapter that:

- Resolves base and quote assets only through explicit Bybit `ExchangeAssetReference` bindings.
- Resolves the canonical instrument only through the registered ordered `(base AssetId, quote AssetId)` Spot identity.
- Creates a Bybit Spot listing using the exact provider symbol and `MarketProduct::Spot`.
- Returns the existing canonical instrument and the referenced canonical assets as a `DiscoveredInstrument`.
- Emits no generic trading-rules snapshot because the available Spot metadata does not establish all required generic quantity-rule semantics. The normalized provider model continues to retain exact provider constraints.
- Leaves application and atomicity to `MarketDiscoveryBatch`.

## Consequences

Bybit Spot symbols can be discovered and associated with canonical instruments without ticker fallback or identity generation. XStocks and ordinary Spot symbols use the same explicit asset-binding boundary; provider-specific multipliers and capabilities remain in normalized metadata and are not transformed by discovery. Generic rules remain absent until the domain can represent the documented constraints without losing denomination or order-type semantics.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [ADR-0035: Canonical Spot Instrument Identity](0035-canonical-spot-instrument-identity.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
- [ADR-0032: Atomic Provider-Neutral Market Discovery](0032-atomic-provider-neutral-market-discovery.md)
