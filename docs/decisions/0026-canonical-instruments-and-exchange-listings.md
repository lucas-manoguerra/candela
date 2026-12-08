# ADR-0026: Canonical instruments and exchange listings

- Status: Accepted
- Date: 2026-12-08

## Context

A canonical instrument may be traded on several exchanges and in multiple market products. The same underlying asset can have distinct spot and derivative listings, and each provider may use a different symbol format. A symbol is therefore not a globally unique instrument identity. The initial exchange set is defined in ADR-0025.

## Decision

- Keep `InstrumentId` as the opaque canonical identity, independent of provider symbols and exchange listings.
- Represent each exchange-specific market representation with `InstrumentListing`, referencing an `InstrumentId` and carrying one `Exchange`, exact `Symbol`, and normalized `MarketProduct`.
- Permit multiple listings to reference the same canonical instrument, including multiple products on the same exchange.
- Do not normalize or infer symbol equivalence in the domain. Provider adapters own raw symbol parsing and mapping to canonical identity.
- Do not embed provider-native instrument IDs, raw category strings, API payloads, transport metadata, or subscription state in `InstrumentListing`.
- Keep `Instrument` and its optional `VenueId` association for compatibility with existing generic venue and aggregated-domain use cases; new exchange market-data integrations should use `InstrumentListing`.
- Treat the combination of exchange, exact symbol, and normalized product specification as listing attributes, not as a substitute for the canonical `InstrumentId`. Persistence may assign a separate durable listing key when its uniqueness and lifecycle rules are defined.

## Consequences

- One canonical instrument can map to multiple exchange-specific spot and derivative listings.
- Same-symbol spot and derivative listings remain distinct through their normalized product specification.
- Provider-specific identity resolution remains replaceable and outside the core domain.
- Listing lifecycle, historical symbol changes, and provider instrument-ID versioning are not defined here; they belong to a subsequent catalog/persistence contract.
