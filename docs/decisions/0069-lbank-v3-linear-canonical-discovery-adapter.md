# ADR-0069: LBank V3 Linear Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

LBank V3 Linear symbol metadata exposes explicit base/quote coins, an exact provider symbol, minimum/maximum quantity, quantityPrecision, pricePrecision, status, fee rates, and the next scheduled status transition.

The original normalizer conservatively retained provider-native quantity semantics because the market-symbol response alone did not describe the order quantity unit. Current V3 documentation now clarifies that quantityPrecision is a decimal increment, position qty is expressed in base-asset units (for example, 1.5 represents 1.5 BTC), and the V3 linear product is the perpetual product. The API still does not define pricePrecision as a tick or minOrderAmount's denomination.

## Decision

Add a provider-specific adapter that:

- Resolves base and quote assets only through explicit LBank ExchangeAssetReference bindings.
- Resolves the canonical derivative only through registered base/quote AssetIds and complete CanonicalDerivativeTerms.
- Maps the V3 linear product to ContractKind::Perpetual and MarginModel::Linear.
- Uses one base-asset unit as the canonical quantity unit and contract size, and the quote asset for linear margin and settlement.
- Preserves the exact provider symbol in the listing.
- Does not create generic trading rules. Although quantityPrecision is a documented base-quantity increment, no exact price tick is provided.
- Does not project minOrderAmount into generic minimum notional because its denomination is unspecified.
- Retains exact quantity increment, minimum/maximum quantities, price precision, maker/taker fees, side-specific price-limit ratios, raw status, and scheduled status transition in normalized provider metadata.
- Does not reinterpret lastDateTime as contract expiry.
- Returns a discovery record; atomic application remains the responsibility of MarketDiscoveryBatch.

## Consequences

LBank V3 linear perpetuals resolve to canonical linear derivatives with base-asset order quantity and quote-denominated settlement. The adapter does not fabricate a price tick or guess the denomination of minOrderAmount. Scheduled status changes remain distinct from contract expiry. Provider-specific constraints and fee metadata remain available.

## References

- [LBank V3: Get Trading Product Information](https://www.lbank.com/apidocs/api-reference/market-data/get-instruments/)
- [LBank V3: Place Order](https://www.lbank.com/apidocs/api-reference/trading/create-order/)
- [LBank V3: Get Current Positions](https://www.lbank.info/apidocs/api-reference/positions/get-positions/)
- [LBank V3 FAQ: Perpetual product URL and migration](https://www.lbank.info/apidocs/guides/faq/)
- [LBank V3: Get Order Details (settlement asset field)](https://www.lbank.com/apidocs/api-reference/orders/get-user-order-detail/)
- [ADR-0045: LBank V3 Linear Metadata Normalization](0045-lbank-v3-linear-metadata-normalization.md)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
