# ADR-0042: BingX USDⓢ-M perpetual metadata normalization

- Status: Accepted
- Date: 2026-12-09

## Context

BingX documents public USDⓢ-M perpetual contract specifications at `GET /openApi/swap/v2/quote/contracts`. The response contains a `data` array with a provider contract ID, `BASE-USDT` symbol, base asset, settlement currency, contract `size`, quantity and price decimal precision, minimum quantity and USDT notional, leverage ceilings, numeric status, API open/close permissions, broker and trigger metadata, fee rates, and lifecycle timestamps.

BingX exposes additional per-contract trading rules through `GET /openApi/swap/v1/tradingRules`. This endpoint requires a current Unix-millisecond `timestamp` even though it is public and unsigned. Its `data` is an object containing minimum coin quantity, minimum USDT notional, maximum open-order count, spread protection threshold, side-specific price ratios, and market-order price tolerance.

The provider documentation distinguishes decimal precision from exchange increments: `pricePrecision` and `quantityPrecision` report decimal places, not a `tickSize` or `stepSize`. The current contract metadata response does not supply those increments. The `size` field is described as contract size/value per contract, but the API reference does not define a sufficiently explicit denomination for Candela to use it as a conversion factor.

## Decision

- Add an isolated `bingx::usdm` adapter with separate parsers for contract specifications and trading rules. The two API responses are independently versioned/queried and must not be silently merged into one assumed atomic snapshot.
- Parse the contracts endpoint's `data` array, preserve provider order, and reject duplicate contract IDs or symbols.
- Preserve `contractId`, exact provider symbol, base asset, and settlement currency. Do not create canonical asset or instrument IDs.
- Preserve `size` as an exact positive decimal string without assigning a denomination or using it for quantity conversion.
- Preserve `quantityPrecision` and `pricePrecision` as decimal-place counts. Do not synthesize quantity increments or price ticks from them.
- Normalize `tradeMinQuantity` as a base-asset `MinimumQuantity` and `tradeMinUSDT` as a USDT-denominated `Notional`.
- Preserve maker/taker/trigger fee rates as exact decimal text. Preserve the deprecated `feeRate` and `tradeMinLimit` fields explicitly as deprecated provider metadata.
- Preserve long and short leverage ceilings independently. They are exchange-defined maxima, not account-specific configured leverage.
- Normalize only documented numeric status `1` to `Trading` and `0` to `Suspended`; retain the original numeric value and map unknown values to `Unknown`.
- Preserve open/close API permissions, broker state, trigger capability, display name, and launch/maintenance/offline timestamps independently.
- Parse trading rules separately: `minSizeCoin` is base-asset quantity, `minSizeUsd` is USDT notional, and `maxNumOrder` is an order-count limit. Preserve price-protection and market-ratio values as exact decimal strings without inventing additional semantics.
- Accept JSON numeric tokens and decimal strings without converting through binary floating point. Use the ingestion crate's existing `serde_json` arbitrary-precision feature.
- Keep HTTP transport, timestamp generation, authentication, WebSocket feeds, order placement, and canonical identity resolution outside this adapter.

## Consequences

BingX USDⓢ-M contract identity and trading constraints are available without conflating them with Spot or Coin-M metadata. The two public endpoints remain independently consumable, and undocumented unit assumptions are avoided. The adapter intentionally does not expose synthetic tick/step values; a future endpoint or documented rule must provide those exact increments before Candela can populate `InstrumentTradingRules` with them.

No new crate dependency is introduced.

## References

- BingX API-owned documentation repository, Swap Market API reference: <https://github.com/BingX-API/api-ai-skills/blob/main/skills/swap-market/api-reference.md>
- BingX API-owned Swap Market skill and endpoint summary: <https://github.com/BingX-API/api-ai-skills/blob/main/skills/swap-market/SKILL.md>
