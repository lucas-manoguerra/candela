# ADR-0040: OKX SWAP and FUTURES metadata normalization

- Status: Accepted
- Date: 2026-12-08

## Context

OKX API v5 exposes `SWAP` and `FUTURES` through the public instruments endpoint, but these product types have different lifecycle semantics. SWAP is perpetual; FUTURES normally has a natural delivery time in `expTime`. The provider also exposes X-Perp contracts through the FUTURES instrument type with `ruleType = xperp`, which are perpetual-style rather than dated futures.

Derivative order quantities (`lotSz`, `minSz`, `maxLmtSz`, `maxMktSz`, `maxTwapSz`, `maxIcebergSz`, and `maxTriggerSz`) are expressed in contract counts. Contract face value and denomination are described independently by `ctVal` and `ctValCcy`; `ctMult` is a separate contract multiplier. `ctType` distinguishes linear from inverse contracts, and `settleCcy` identifies the margin and settlement currency. These fields must not be inferred from instrument symbols.

## Decision

- Add an isolated normalizer under `candela-ingestion::providers::okx::derivatives`, with explicit `Swap` and `Futures` endpoint selection and validation of each row's `instType`.
- Validate the response-level API code, reject duplicate instrument IDs, preserve response order, and ignore unrelated provider fields.
- Preserve exact provider `instId`, `instFamily`, `uly`, raw `ctType`, raw state, and `ruleType`; do not create canonical asset or instrument identities.
- Normalize recognized `ctType` values (`linear`, `inverse`) into `MarginModel`. Unknown values remain preserved and do not produce fabricated `MarketProduct` terms.
- Preserve `ctVal` as a positive asset-denominated `ContractSize` using `ctValCcy`. Preserve `ctMult` separately as its original validated decimal text; do not silently fold it into `ctVal` or lose its precision.
- Treat all derivative size constraints as contract counts. Preserve optional maximum sizes separately for limit, market, TWAP, iceberg, and trigger orders.
- Normalize every SWAP as perpetual. Normalize ordinary FUTURES as dated contracts and require a valid millisecond `expTime`. Treat FUTURES with `ruleType = xperp` as perpetual-style contracts. Preserve the provider `expTime` separately because for SWAP it represents an instrument offline timestamp, not contract expiry.
- Use `settleCcy` for both margin and settlement asset fields, as defined by OKX. Preserve the provider contract model separately so unknown `ctType` cannot be mistaken for a supported linear/inverse product.
- Preserve raw provider state; map known states conservatively and unknown states to `Unknown`.
- Keep HTTP, authentication, WebSocket, account-specific leverage, order submission, and canonical identity resolution outside this module.

## Consequences

Candela can distinguish perpetual swaps, dated futures, and X-Perp contracts while retaining exact contract denomination and provider multiplier metadata. The parser does not assume that a ticker or underlying string is a stable asset identity. No new dependency is introduced. The implementation remains replaceable independently of the OKX Spot adapter and transport layer.

The normalizer also preserves the exchange-defined maximum leverage ceiling (`lever`) independently from any account-specific leverage setting, the optional FUTURES cross daily-settlement flag (`futureSettlement`), and the maximum stop-market contract count (`maxStopSz`).

For pre-market X-Perp FUTURES, `ruleType` remains `pre_market`; OKX documents `preMktSwTime` as the transition timestamp for that product. The parser therefore recognizes this combination as perpetual-style while preserving the transition timestamp separately, rather than incorrectly requiring a dated expiry.
