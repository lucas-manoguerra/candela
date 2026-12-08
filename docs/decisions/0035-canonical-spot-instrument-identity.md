# ADR-0035: Canonical spot instrument identity

- Status: Accepted
- Date: 2026-12-08

## Context

Exchange listings use provider-specific symbols (`BTCUSDT`, `BTC-USDT`, and others), while `CanonicalInstrument` already records stable base and quote `AssetId` values. Spot instruments represent an ordered exchange of those two exact assets. The catalog previously allowed two different `InstrumentId` values to describe the same ordered spot asset pair, which could split one economic spot market into duplicate canonical identities.

Derivative identity requires additional contract terms. The current `CanonicalInstrument` records only underlying/base and quote assets, while derivative margin and settlement denominations are currently represented by `AssetCode` on each listing's `MarketProduct`. Ticker strings alone are not sufficient to safely resolve derivative identity across venues.

## Decision

- Define the canonical spot identity key as the ordered pair `(base AssetId, quote AssetId)`.
- Index explicitly registered Spot instruments by this key in `MarketCatalog`.
- Provide exact lookup from the ordered asset pair to the registered `InstrumentId`.
- Reject registration of a second Spot instrument ID for an already registered pair.
- Keep exchange symbols, listing IDs, and provider-native naming out of the canonical key.
- Do not automatically create IDs or infer derivative equivalence. Derivative resolution is deferred until margin, settlement, contract denomination/size, and expiry semantics can be represented with stable asset identities and sufficient contract detail.

## Consequences

- Different exchange symbols can resolve to the same registered Spot instrument after their base and quote references have been explicitly mapped to canonical assets.
- Reversed pairs remain distinct; `BTC/USDT` is not `USDT/BTC`.
- Spot and derivative instruments over the same assets remain distinct.
- Duplicate canonical Spot IDs for the same ordered pair are rejected deterministically.
- No new dependencies are required; the index uses `BTreeMap` and stable domain IDs.

## Validation

Tests cover ordered pair lookup, reverse-pair distinction, duplicate pair conflict without mutation, and separation of Spot from Derivative instruments.
