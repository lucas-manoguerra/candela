# ADR-0058: Bybit Inverse Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Bybit V5 Inverse metadata provides base/quote/settlement coin codes, contract lifecycle, price and lot-size filters, and provider-specific risk and order limits. The normalized provider model explicitly represents inverse order quantity as USD-denominated contracts, with one contract representing one USD.

Inverse contracts have different economics from Linear contracts: contract value and order quantity are USD-denominated, while the contract-level reference margin denomination and inverse PnL/settlement use the underlying asset. Fees use the documented settlement asset. Account collateral eligibility is a separate account policy and is not described by the contract margin asset. The canonical identity model captures contract denomination, payoff model, reference margin asset, settlement asset, and lifecycle using stable asset identities.

## Decision

Add a provider-specific adapter that:

- Resolves base, quote, and settlement assets only through explicit Bybit `ExchangeAssetReference` bindings.
- Requires the explicit settlement asset to resolve to the same canonical asset as the underlying/base asset.
- Requires the normalized quantity unit to be a contract count denominated in the quote asset; canonical per-contract size is derived from that exact amount and the quote asset's canonical `AssetId`.
- Supports only recognized `InversePerpetual` and `InverseFutures` lifecycles; dated futures require the exact parsed delivery instant.
- Resolves the canonical derivative only through its registered base/quote `AssetId` values and complete `CanonicalDerivativeTerms`.
- Uses `MarginModel::Inverse`, the underlying as contract-level reference margin and settlement asset, and the USD-denominated canonical contract size. This does not enumerate eligible account collateral assets.
- Preserves the provider's `OrderQuantityUnit::Contracts` for trading-rule quantity increments and minimums. It does not reinterpret USD contract counts as base-asset volume.
- Creates generic trading rules only when both price and lot-size filters are present. The snapshot includes tick size, quantity step, minimum quantity, native quantity unit, and normalized status.
- Does not project `minNotionalValue` or provider maximum-order limits into generic rules. These remain available on the normalized Bybit model; provider-specific maximum-order semantics are not part of the generic rules snapshot, and the instrument endpoint does not explicitly declare the minimum-notional denomination.
- Returns a discovery record; atomic application remains the responsibility of `MarketDiscoveryBatch`.

## Consequences

Inverse perpetual and dated-future listings can be associated with canonical contracts without ticker fallback or denomination ambiguity. Missing bindings, missing settlement metadata, settlement assets that differ from the underlying, unsupported contract lifecycles, unregistered canonical contracts, and inconsistent quantity denominations fail explicitly. Incomplete filters do not prevent listing discovery, but they do prevent creation of a generic rules snapshot.

The adapter remains separate from the Linear USD-M adapter because the two product categories have different quantity, payoff denomination, reference margin, and settlement semantics.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Bybit Inverse Contract FAQ](https://www.bybit.com/en/help-center/article/Inverse-Contract-FAQ)
- [Introduction to Inverse Perpetual and Expiry Contracts](https://www.bybit.com/en/help-center/article/Introduction-to-Inverse-Contract)
- [ADR-0052: Bybit V5 Inverse Metadata Normalization](0052-bybit-v5-inverse-metadata-normalization.md)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
- [ADR-0031: Explicit Derivative Order Quantity Denomination](0031-explicit-derivative-order-quantity-denomination.md)
