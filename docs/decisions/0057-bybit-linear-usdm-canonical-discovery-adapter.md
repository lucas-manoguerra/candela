# ADR-0057: Bybit Linear USD-M Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Bybit V5 Linear metadata provides base/quote/settlement coin codes, contract lifecycle, price and lot-size filters, and provider-specific risk and order limits. Discovery must resolve these values into previously registered canonical identities without generating IDs or matching assets by ticker alone.

The Linear category represents quote-settled linear derivatives. The order API specifies that perpetual and futures order quantities use base coin. The instrument endpoint documents `tickSize`, `qtyStep`, and `minOrderQty` as order increments/minimums, while `minNotionalValue` is retained without a denomination in the normalized provider model.

## Decision

Add a provider-specific adapter that:

- Resolves base, quote, and settlement assets only through explicit Bybit `ExchangeAssetReference` bindings.
- Requires the settlement asset to be the same canonical asset as the quote asset for this USD-M adapter.
- Supports only recognized `LinearPerpetual` and `LinearFutures` lifecycles; dated futures require the exact parsed delivery instant.
- Resolves the canonical derivative only through its registered base/quote AssetIds and complete `CanonicalDerivativeTerms`.
- Uses `MarginModel::Linear`, quote-denominated margin/settlement asset, and a one-base-asset canonical size.
- Uses `OrderQuantityUnit::BaseAsset` for the native order quantity.
- Creates generic trading rules only when both price and lot-size filters are present. The snapshot includes tick size, quantity step, minimum quantity, and normalized status.
- Does not project provider minimum-notional or maximum-order limits into generic rules. Those values remain available on the normalized Bybit model; the current generic snapshot has no provider-specific maximum-order semantics and no denomination for `minNotionalValue`.
- Returns a discovery record; atomic application remains the responsibility of `MarketDiscoveryBatch`.

## Consequences

Linear perpetual and dated-future listings can be associated with canonical contracts without ticker fallback. Unsupported contract types, missing settlement assets, mismatched quote/settlement identities, missing asset bindings, and missing canonical contracts fail explicitly. Incomplete filters do not prevent listing discovery, but they do prevent creation of a generic rules snapshot.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Bybit V5 Place Order](https://bybit-exchange.github.io/docs/v5/order/create-order)
- [ADR-0054: Canonical Option Contract Identity](0054-canonical-derivative-option-identity.md)
- [ADR-0055: Bybit Options Canonical Discovery Adapter](0055-bybit-options-canonical-discovery-adapter.md)
- [ADR-0035: Canonical Spot Instrument Identity](0035-canonical-spot-instrument-identity.md)
