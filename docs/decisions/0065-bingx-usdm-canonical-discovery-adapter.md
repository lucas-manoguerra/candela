# ADR-0065: BingX USD-M Perpetual Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

BingX Swap contract metadata exposes a base asset, settlement/margin currency, a BASE-QUOTE symbol, provider size, quantity and price precision, minimum base quantity, minimum USDT notional, and lifecycle/permission fields.

The API documentation states that order quantity and market-data quantity are expressed in base-asset units. It describes precision fields as decimal-place counts, not increments. The separate trading-rules endpoint provides minimum sizes and risk controls but does not provide a generic price tick or quantity step. The provider size field is retained as exact metadata because its conversion role must not be inferred from precision or minimum quantity.

## Decision

Add a provider-specific adapter that:

- Parses the exact provider symbol as one BASE-QUOTE pair.
- Verifies the symbol base resolves to the same canonical asset as the explicit provider base-asset field.
- Resolves base and quote assets only through explicit BingX asset-reference bindings.
- Resolves the explicit settlement/margin currency through an explicit BingX binding and requires it to resolve to the same canonical identity as the symbol quote asset.
- Supports the contracts endpoint's perpetual lifecycle as `ContractKind::Perpetual` with `MarginModel::Linear`.
- Uses one base-asset unit as the canonical quantity unit and contract size. The provider size field remains unchanged in the normalized model and is not applied as an additional conversion multiplier.
- Preserves the exact provider symbol in a derivative listing and requires the complete canonical derivative identity to be registered in advance.
- Does not create a generic trading-rules snapshot. QuantityPrecision and PricePrecision are decimal-place counts, not increments; minimum quantity and minimum USDT notional remain in normalized provider metadata until exact tick and step rules are available.
- Leaves side-specific API open/close permissions, broker state, leverage limits, and trigger capabilities in normalized provider metadata.
- Returns a discovery record; atomic application remains the responsibility of `MarketDiscoveryBatch`.

## Consequences

BingX USD-M perpetuals can resolve to canonical linear derivatives without confusing base-asset quantity with contract multipliers or precision values. Settlement and quote identity must agree. The adapter deliberately publishes no generic rules snapshot rather than fabricating price or quantity increments. Provider minimums, size, permissions, and leverage metadata remain available to execution and risk adapters.

## References

- [BingX API AI Skills: Swap Market API Reference](https://github.com/BingX-API/api-ai-skills/blob/main/skills/swap-market/api-reference.md)
- [BingX API AI Skills: Swap Trading API Reference](https://github.com/BingX-API/api-ai-skills/blob/main/skills/swap-trade/api-reference.md)
- [ADR-0042: BingX USD-M Contract Metadata Normalization](0042-bingx-usdm-contract-metadata-normalization.md)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
