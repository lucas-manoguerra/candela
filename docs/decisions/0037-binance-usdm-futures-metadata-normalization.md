# ADR-0037: Binance USD-M Futures metadata normalization

- Status: Accepted
- Date: 2026-12-08

## Context

Binance exposes USD-M Futures market metadata through `GET /fapi/v1/exchangeInfo`. Its symbols include a tradable `symbol`, a potentially shared `pair`, `contractType`, `deliveryDate`, `onboardDate`, `status`, base/quote/margin asset codes, and symbol filters. Contract lifecycle values and status values are provider enums that may evolve. Precision fields such as `pricePrecision` and `quantityPrecision` are not substitutes for actual tick/step filters.

The provider-neutral ingestion crate already parses Spot metadata. USD-M Futures is a distinct product family with different lifecycle metadata and must not be conflated with Spot or COIN-M.

## Decision

- Add a dedicated Binance USD-M Futures `exchangeInfo` parser under `providers::binance::um_futures`.
- Preserve exact provider `symbol` and `pair` independently. Multiple delivery contracts may share a pair while remaining distinct listings.
- Preserve raw `contractType` and status values. Normalize only documented contract types and statuses; unknown values remain available and map to `None`/`TradingStatus::Unknown` rather than being guessed.
- Convert dated contract delivery and onboarding timestamps from Unix milliseconds to exact `MarketTimestamp` values. Perpetual sentinel delivery dates are not exposed as expiries.
- Preserve base, quote, and margin asset tickers separately. Do not infer canonical `AssetId`, settlement identity, or derivative economic equivalence from ticker strings.
- Parse `PRICE_FILTER`, `LOT_SIZE`, `MARKET_LOT_SIZE`, and `MIN_NOTIONAL` independently. Zero-valued disabled price bounds, price ticks, quantity maxima, and quantity steps are represented as absent constraints.
- Ignore unknown filter types while rejecting duplicate recognized filters and duplicate exact symbols.
- Expose the symbol quote asset as the denomination of order notional values (price multiplied by quantity), without resolving it to a canonical asset identity.
- Do not interpret `pricePrecision` or `quantityPrecision` as tick size or step size.
- Keep transport, authentication, canonical identity resolution, and catalog mutation outside this parser.

## Consequences

- USD-M Futures metadata can be validated independently of Spot and COIN-M adapters.
- Consumers receive both the raw provider taxonomy and conservative normalized values.
- The parser does not claim a canonical settlement asset or contract multiplier where this endpoint's metadata is insufficient; those require explicit downstream normalization.
- No new dependency is introduced; the existing `serde_json` and exact domain decimal/time types are reused.

## References

- Binance USD-M Futures Exchange Information: `https://developers.binance.com/en/docs/catalog/core-trading-derivatives-trading-usd-s-m-futures/api/rest-api/market-data` (`GET /fapi/v1/exchangeInfo`).
- Binance USD-M public API definitions and contract/status enums: `https://developers.binance.com/zh-CN/docs/products/derivatives-trading-usds-futures/common-definition`.
- Binance USD-M connector implementation documenting the exchange information endpoint: `https://github.com/binance/binance-futures-connector-python/blob/main/binance/um_futures/market.py`.

## Validation

Tests cover perpetual and dated contracts, all documented contract types including perpetual-delivering, timestamp conversion, status normalization, unknown-value preservation, exact decimal filters, disabled zero constraints, duplicate symbols/filters, and required metadata. Workspace tests, formatting, Clippy, documentation, MSRV checks, and diff validation are required before review.
