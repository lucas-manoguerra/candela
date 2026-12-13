# ADR-0032: Atomic provider-neutral market discovery coordination

- Status: Accepted
- Date: 2026-12-08

## Context

Candela has canonical asset and instrument metadata, exchange listings, and versioned listing-scoped trading rules in `candela-domain`. The initial provider-neutral ingestion crate described by ADR-0023 does not yet exist. Provider adapters need a boundary that accepts normalized metadata without introducing exchange wire schemas into the domain or storage crates.

Applying a multi-instrument discovery response record-by-record directly to the live catalog can leave partially registered metadata if a later record is invalid. Exchange metadata refreshes must therefore have a clear batch consistency boundary.

## Decision

- Add `candela-ingestion` as a workspace crate depending only on `candela-domain` and the shared error library.
- Introduce `DiscoveredInstrument` and `MarketDiscoveryBatch` as provider-neutral application inputs composed exclusively of validated domain values.
- Apply a batch against a staged clone of `MarketCatalog`, publishing the staged catalog only after every record succeeds. Any error leaves the caller's catalog unchanged and reports the zero-based failing record index.
- Preserve domain catalog semantics for exact replay, immutable identity mappings, listing-key conflicts, and rules revision validation.
- Keep provider raw payloads, provider-native IDs, transport, authentication, retries, pagination, and network dependencies outside this initial crate API.
- Keep trade/event ingestion and durable projection coordination separate; this batch is specifically for instrument metadata discovery.

## Consequences

- A malformed or conflicting record cannot partially mutate the in-memory market catalog.
- Provider normalizers can be developed independently and submit the same domain snapshot contract.
- The staged clone provides a simple correctness-first atomicity boundary; its memory/time cost is proportional to the catalog size and should be measured before introducing a more complex transaction API.
- Persistence, incremental streaming of discovery pages, deletion/delisting reconciliation, provider-specific identity mapping, and adapter implementations remain future work.

## Validation

Tests cover successful application, exact replay, empty batches, and rollback when a later record fails. The workspace CI validates the crate under the pinned MSRV and quality pipeline.
