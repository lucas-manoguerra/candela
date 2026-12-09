# ADR-0059: Binance Spot Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Binance Spot `exchangeInfo` metadata is normalized independently from canonical asset and instrument identity. Discovery must associate a provider symbol with an existing canonical Spot pair without deriving stable IDs or treating ticker equality as proof of identity.

The normalizer exposes exact base/quote asset codes, a price tick, the standard `LOT_SIZE` minimum and step, a separate `MARKET_LOT_SIZE`, and one or more notional filters. Notional filters retain their kind and market-order applicability flags. The generic trading-rules model currently represents one minimum-notional value without order-type applicability or filter provenance.

## Decision

Add a provider-specific adapter that:

- Resolves base and quote assets only through explicit Binance `ExchangeAssetReference` bindings.
- Resolves the canonical instrument only through the registered ordered `(base AssetId, quote AssetId)` Spot identity.
- Creates a Binance Spot listing using the exact provider symbol and `MarketProduct::Spot`.
- Returns the existing canonical instrument and referenced canonical assets as a `DiscoveredInstrument`.
- Creates generic trading rules only when both the price increment and standard `LOT_SIZE` quantity increment are available. The snapshot uses base-asset quantity units, the standard lot minimum when present, and the normalized provider status.
- Does not substitute `MARKET_LOT_SIZE` for standard order quantity rules. Market-order-specific constraints remain available on the normalized provider model.
- Does not project `MIN_NOTIONAL` or `NOTIONAL` into generic minimum-notional rules because the generic model cannot preserve the filter kind and market-order applicability semantics.
- Leaves application and atomicity to `MarketDiscoveryBatch`.

## Consequences

Binance Spot symbols can be associated with canonical instruments without ticker fallback or identity generation. Standard limit-order increments are available in the generic catalog when the source supplies both required increments. Market-order quantity and notional constraints remain provider-specific, avoiding loss of applicability semantics. Incomplete price or standard lot-size metadata does not prevent listing discovery, but no generic rules snapshot is created.

## References

- [Binance Spot REST API: Exchange Information](https://github.com/binance/binance-spot-api-docs/blob/master/rest-api.md#exchange-information)
- [Binance Spot API: Filters](https://github.com/binance/binance-spot-api-docs/blob/master/filters.md)
- [ADR-0035: Canonical Spot Instrument Identity](0035-canonical-spot-instrument-identity.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
- [ADR-0032: Atomic Provider-Neutral Market Discovery](0032-atomic-provider-neutral-market-discovery.md)
