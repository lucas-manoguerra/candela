# ADR-0066: LBank V3 Spot Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

LBank API V3 Spot symbol metadata exposes exact base/quote asset codes and provider symbol, minimum/maximum quantity, minimum/maximum order amount, pricePrecision, quantityPrecision, provider state, fee rates, and side-specific price-limit ratios.

The normalizer establishes quantityPrecision as an exact base-quantity increment. The API does not define pricePrecision as a tick increment and does not specify the denomination of minOrderAmount/maxOrderAmount. The generic trading-rules model requires a price increment and cannot safely represent an amount with unknown denomination.

## Decision

Add a provider-specific adapter that:

- Resolves base and quote assets only through explicit LBank ExchangeAssetReference bindings.
- Resolves the canonical instrument only through the registered ordered base/quote AssetId Spot identity.
- Creates an LBank Spot listing using the exact provider symbol.
- Returns the existing canonical instrument and referenced canonical assets as a DiscoveredInstrument.
- Does not create a generic trading-rules snapshot. The known quantity increment alone is insufficient because no documented price tick is available.
- Retains minimum/maximum quantities, minimum/maximum order amounts, price precision, maker/taker fee rates, side-specific price-limit ratios, raw provider status, and scheduled status transitions in normalized provider metadata.
- Does not infer the denomination of minOrderAmount from the quote ticker.
- Leaves application and atomicity to MarketDiscoveryBatch.

## Consequences

LBank Spot symbols resolve to canonical pairs without ticker fallback or generated IDs. The exact base-quantity increment remains available to provider-aware consumers. No generic trading rules are emitted until a documented price tick and notional denomination are available, avoiding false precision or currency assumptions. Provider fees, limits, and status transitions remain preserved.

## References

- [LBank API V3 documentation](https://www.lbank.com/docs/index.html)
- [ADR-0044: LBank V3 Spot Metadata Normalization](0044-lbank-v3-spot-metadata-normalization.md)
- [ADR-0035: Canonical Spot Instrument Identity](0035-canonical-spot-instrument-identity.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
