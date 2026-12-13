# ADR-0028: Canonical asset and instrument metadata

- Status: Accepted
- Date: 2026-12-08

## Context

`InstrumentId` and exchange listings provide stable references but do not describe the economic assets represented by an instrument. Tickers are not stable asset identities: codes can be reused, vary by provider, or refer to different token/network representations. Exchange symbols also encode venue-specific formatting and must not define canonical economic identity.

## Decision

- Introduce opaque `AssetId` values independent of tickers and display names.
- Model `Asset` as descriptive metadata containing an `AssetId`, canonical `AssetCode`, and validated display name. Chain/network-specific token identity remains the responsibility of a future explicit asset-identity extension; ticker equality must not imply asset equality.
- Introduce `CanonicalInstrument`, which combines the existing stable `InstrumentId`, an `InstrumentKind`, and explicit base/underlying and quote `AssetId` references.
- Keep exchange-facing symbols and provider identifiers in `InstrumentListing` and adapter boundaries.
- Keep exact derivative contract, margin, settlement, and expiry terms on `MarketProduct::Derivative` at the listing level. These terms can differ by venue and are not inferred from the canonical pair.
- Preserve the existing generic `Instrument` API for compatibility; do not silently reinterpret its symbol as a canonical pair.
- Do not add persistence, asset discovery, identity generation, ticker aliasing, or automatic resolution in this change.

## Consequences

- Canonical instrument definitions can describe economic base/quote relationships without relying on exchange symbols.
- Multiple assets may share a code while retaining distinct stable IDs; integrations must resolve identity explicitly.
- The model is descriptive and in-memory. A registry/catalog and durable lifecycle remain separate design work.
- Derivative listing terms remain explicit and provider-neutral, while the canonical instrument identifies the underlying/quote relationship.
