# ADR-0061: Binance COIN-M Futures Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Binance COIN-M Futures metadata exposes base, quote, and margin asset codes; raw contract lifecycle; an explicit quote-denominated contract multiplier; and separate standard and market contract-count filters. Unlike USD-M, order quantities count contracts rather than base-asset units.

The canonical derivative model represents inverse PnL settlement in the underlying asset and independently represents the contract-level reference margin asset. The normalized provider model preserves the exact provider margin asset even when it differs from the base and quote assets. Account collateral eligibility remains outside canonical contract terms.

## Decision

Add a provider-specific adapter that:

- Resolves base, quote, and margin assets only through explicit Binance `ExchangeAssetReference` bindings.
- Verifies that the normalized contract multiplier is denominated in the provider's quote asset.
- Maps `PERPETUAL` to `ContractKind::Perpetual` and `CURRENT_QUARTER` / `NEXT_QUARTER` to `ContractKind::DatedFuture` using the exact parsed delivery instant. Unknown contract types fail closed.
- Resolves the canonical derivative only through registered base/quote `AssetId` values and complete `CanonicalDerivativeTerms`.
- Uses `MarginModel::Inverse`, the explicitly bound provider reference margin asset, and the base/underlying asset as the inverse PnL settlement asset.
- Derives canonical contract size from the exact provider multiplier and quote-asset `AssetId`; it does not hardcode the commonly documented 100 USD BTC multiplier.
- Preserves the provider contract count as `OrderQuantityUnit::Contracts` with the exact quote-denominated multiplier in both canonical identity and trading rules.
- Creates generic trading rules only when both price tick and standard `LOT_SIZE` contract-count increment are available. The snapshot includes the minimum contract count and normalized status.
- Does not substitute `MARKET_LOT_SIZE` for standard quantity rules; market-order-specific constraints and provider maximums remain in normalized metadata.
- Returns a discovery record; atomic application remains the responsibility of `MarketDiscoveryBatch`.

## Consequences

COIN-M listings retain their inverse economics and exact contract multiplier without confusing contract counts with base-asset volume. The contract-level reference margin asset remains independently represented from the underlying settlement asset; account collateral eligibility is outside canonical terms. Perpetual and quarterly contracts can be resolved using stable canonical terms and exact expiry. Unknown contract types and incomplete canonical bindings fail explicitly. Incomplete filters do not prevent listing discovery but do prevent a generic rules snapshot.

## References

- [Binance COIN-M Futures: Exchange Information](https://developers.binance.com/docs/derivatives/coin-margined-futures/market-data/rest-api/Exchange-Information)
- [Binance: How to Calculate Profit and Loss for Futures Contracts](https://www.binance.com/en/support/faq/detail/3a55a23768cb416fb404f06ffedde4b2)
- [Binance COIN-M Futures: Historical Trades](https://developers.binance.com/docs/derivatives/coin-margined-futures/market-data/rest-api/Old-Trades-Lookup)
- [ADR-0038: Binance COIN-M Futures Metadata Normalization](0038-binance-coinm-futures-metadata-normalization.md)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
- [ADR-0031: Explicit Derivative Order Quantity Denomination](0031-explicit-derivative-order-quantity-denomination.md)
