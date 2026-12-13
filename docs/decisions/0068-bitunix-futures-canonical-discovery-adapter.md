# ADR-0068: Bitunix Futures Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

Bitunix futures pair metadata exposes base/quote tickers, a concatenated BASEQUOTE symbol, minimum and maximum order quantities in base currency, precision counts, status, API support, leverage configuration, funding bounds, launch time, and scheduled delisting time.

Bitunix's current futures products are USDT-margined perpetual contracts. Its product guidance identifies USDT as the settlement currency, while its quantity guidance describes the entered quantity as the underlying token amount. The public pair endpoint does not expose exact price ticks or quantity steps; precision fields are maximum decimal-place counts. A scheduled delist time is not a contract expiry.

## Decision

Add a provider-specific adapter that:

- Validates the exact provider symbol against the concatenated base/quote metadata.
- Resolves base and quote assets only through explicit Bitunix ExchangeAssetReference bindings.
- Supports the currently documented USDT-margined perpetual product as ContractKind::Perpetual and MarginModel::Linear. Non-USDT quote assets fail closed.
- Uses the explicitly bound quote asset (USDT) for both margin and settlement, and one base-asset unit as the canonical quantity unit and contract size.
- Resolves the canonical derivative only through registered base/quote AssetIds and complete CanonicalDerivativeTerms.
- Preserves the exact provider symbol in the derivative listing.
- Does not create a generic trading-rules snapshot. BasePrecision and QuotePrecision are decimal-place counts, not exact quantity steps or price ticks.
- Retains minimum/maximum base quantities, price offsets, leverage settings, raw margin-mode value, funding bounds, API support, launch time, and scheduled delist time in the normalized provider model.
- Does not reinterpret delistTime as expiry or defaultMarginMode as the instrument's margin model.
- Returns a discovery record; atomic application remains the responsibility of MarketDiscoveryBatch.

## Consequences

Bitunix USDT perpetuals resolve to canonical linear derivatives with explicit base-asset quantity and USDT settlement semantics. Precision values are not fabricated into increments, and scheduled delisting does not alter perpetual identity. Provider risk, leverage, funding, and API-support metadata remain available to downstream execution and risk adapters.

## References

- [Bitunix API: Get Futures Trading Pairs](https://www.bitunix.com/api-docs/futures/market/get_trading_pairs.html)
- [Bitunix Futures: Web Terms and UI Guide](https://www.bitunix.com/hub/academy/trading-guide/futures-independent-trading-quick-start/futures-essential-course-understand-the-nouns-on-bitunix-futures-trading-page-in-one-article-web)
- [Bitunix Futures: Full Order Trading Guide](https://www.bitunix.com/hub/helpcenter/article/bitunix-futures-full-order-trading-guide-web?id=192)
- [ADR-0048: Bitunix Futures Market Metadata Normalization](0048-bitunix-futures-market-metadata-normalization.md)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
