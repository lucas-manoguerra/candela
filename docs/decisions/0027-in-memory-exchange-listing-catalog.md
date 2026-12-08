# ADR-0027: In-memory exchange listing catalog

- Status: Accepted
- Date: 2026-12-08

## Context

`InstrumentListing` defines a normalized exchange-facing representation, but consumers need a deterministic way to resolve an exact exchange symbol and product to a canonical `InstrumentId`. Resolution must not depend on provider symbol heuristics or silently assign one listing to multiple canonical instruments.

## Decision

- Add a provider-neutral, in-memory `ListingCatalog` to `candela-domain`.
- Register canonical `InstrumentId` values explicitly before adding listings. The catalog does not own descriptive asset metadata or generate canonical IDs.
- Identify a listing within the catalog by the exact tuple `(Exchange, Symbol, MarketProduct)`. Product is part of the key because spot and derivatives may share a symbol on one exchange.
- Permit multiple exchange/product listings to map to one canonical instrument.
- Make exact replay of an existing mapping idempotent. Reject reuse of the same listing key for a different canonical instrument; never overwrite silently.
- Resolve only exact keys. Case folding, alias handling, provider-native IDs, contract inference, and symbol equivalence remain adapter or explicit identity-resolution responsibilities.
- Keep this first catalog in-memory and deterministic. Persistence, listing lifecycle/history, canonical identity generation, metadata, and provider discovery are separate contracts and are not implied by this type.

## Consequences

- Domain consumers can resolve normalized exchange listings without depending on a provider SDK or storage engine.
- Conflicting canonical mappings fail explicitly and leave catalog state unchanged.
- The implementation is a bounded lookup contract, not yet a complete market-instrument master database.
- A future persistence adapter can implement the same invariants without coupling `candela-domain` to SQLite.
