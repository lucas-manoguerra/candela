# ADR-0067: Bitunix Spot Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Bitunix Spot pair metadata exposes an optional opaque pair ID, base and quote ticker strings, decimal-place precision counts, minimum price and volume fields, status/display flags, and an unlabeled precision array. The pair-list response does not contain a symbol field; the documented Spot order API uses concatenated BASEQUOTE symbols.

The generic trading-rules model requires exact price and quantity increments. Bitunix base/quote precision values are decimal-place counts, the precision array has no documented element semantics, and the minimum-price field has ambiguous units.

## Decision

Add a provider-specific adapter that:

- Resolves the exact provider base and quote ticker strings only through explicit Bitunix ExchangeAssetReference bindings.
- Resolves the canonical instrument only through the registered ordered base/quote AssetId Spot identity.
- Uses the normalizer's documented BASEQUOTE request symbol as the exact exchange listing symbol; it does not use the opaque pair ID as canonical identity.
- Returns the existing canonical instrument and referenced canonical assets as a DiscoveredInstrument.
- Does not create generic trading rules. Decimal-place precision, the unlabeled precision array, and ambiguous minimum-price metadata are not converted into ticks or steps.
- Retains the opaque pair ID, minimum volume, raw precision values, minimum-price text, display flags, provider state, and opening-time text in the normalized provider model.
- Leaves application and atomicity to MarketDiscoveryBatch.

## Consequences

Bitunix Spot pairs resolve to canonical asset pairs without deriving IDs from tickers or provider pair IDs. The exact documented request symbol is retained. No generic rules are published until Bitunix documents exact price/quantity increments and the meaning of its minimum-price and precision-array fields.

## References

- [Bitunix Spot Public API: Pair List](https://www.bitunix.com/api-docs/spots/en_us/public/)
- [Bitunix Spot Order API](https://www.bitunix.com/api-docs/spots/en_us/order/)
- [ADR-0047: Bitunix Spot Pair Metadata Normalization](0047-bitunix-spot-pair-metadata-normalization.md)
- [ADR-0035: Canonical Spot Instrument Identity](0035-canonical-spot-instrument-identity.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
