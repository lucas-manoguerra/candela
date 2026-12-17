# ADR-0060: Binance USD-M Futures Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Binance USD-M Futures `exchangeInfo` metadata is normalized independently from canonical asset and derivative identity. The provider exposes base, quote, and margin asset codes; contract type and exact delivery date; standard and market lot-size filters; price filters; and a quote-denominated minimum notional.

The canonical derivative model represents linear payoff and settlement in the quote asset. It supports perpetual and dated-future lifecycles but does not model a perpetual contract's separate delivery-phase lifecycle.

## Decision

Add a provider-specific adapter that:

- Resolves base, quote, and margin assets only through explicit Binance `ExchangeAssetReference` bindings.
- Requires the resolved provider margin asset to equal the quote asset by canonical `AssetId` for this Binance USD-M adapter. This is a fail-closed, product-specific acceptance rule for the supported USD-M contract family; it is not a general invariant implied by `MarginModel::Linear`. The domain payoff model describes quote-denominated PnL, while the canonical contract terms retain the provider-defined reference margin asset and settlement asset as explicit, independently identified dimensions.
- Maps recognized `PERPETUAL` to `ContractKind::Perpetual`, and recognized month/quarter contracts to `ContractKind::DatedFuture` using the exact parsed `deliveryDate`.
- Rejects unknown contract types and `PERPETUAL_DELIVERING`; the latter's delivery-phase semantics cannot be represented without losing lifecycle information.
- Resolves the canonical derivative only through registered base/quote `AssetId` values and complete `CanonicalDerivativeTerms`.
- Uses a canonical contract size of one base-asset unit, `MarginModel::Linear`, and the explicitly resolved quote asset for both margin and settlement.
- Preserves the exact Binance symbol in a `MarketProduct::Derivative` listing.
- Creates generic trading rules only when both `PRICE_FILTER.tickSize` and standard `LOT_SIZE.stepSize` are available. Quantities use `OrderQuantityUnit::BaseAsset`; the snapshot includes the standard minimum quantity, quote-denominated `MIN_NOTIONAL` when present, and normalized status.
- Does not substitute `MARKET_LOT_SIZE` for standard quantity rules. Market-order-specific constraints and provider maximums remain in normalized provider metadata.
- Returns a discovery record; atomic application remains the responsibility of `MarketDiscoveryBatch`.

## Consequences

Binance USD-M perpetual and dated contracts can be associated with canonical identities without ticker fallback or generated IDs. The quote/margin identity check is a product-specific acceptance rule for this Binance USD-M adapter. It prevents a supported listing from being registered when its provider-defined reference margin asset contradicts the adapter's documented USD-M product expectation; it does not establish a universal invariant for linear contracts or account collateral. The exact expiry is part of canonical identity. Unsupported delivery-phase and unknown contract types fail closed. Incomplete filters do not prevent listing discovery but do prevent a generic rules snapshot.

## References

- [Binance USD-M Futures: Exchange Information](https://developers.binance.com/docs/derivatives/usds-margined-futures/market-data/rest-api/Exchange-Information)
- [Binance USD-M Futures: New Order](https://developers.binance.com/docs/derivatives/usds-margined-futures/trade/rest-api/New-Order)
- [Binance USD-M Futures: Account Trade List](https://developers.binance.com/docs/derivatives/usds-margined-futures/trade/rest-api/Account-Trade-List)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
- [ADR-0037: Binance USD-M Futures Metadata Normalization](0037-binance-usdm-futures-metadata-normalization.md)
- [ADR-0034: Exchange-Scoped Asset Identity Bindings](0034-exchange-scoped-asset-identity-bindings.md)
