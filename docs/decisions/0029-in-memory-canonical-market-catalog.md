# ADR-0029: In-memory canonical market catalog

- Status: Accepted
- Date: 2026-12-08

## Context

Assets, canonical instruments, and exchange listings are modeled independently. A composition boundary is needed to enforce referential integrity without coupling domain types to persistence or provider adapters.

## Decision

- Introduce an in-memory `MarketCatalog` as the consistency boundary for asset metadata, canonical instruments, and exchange listings.
- Asset IDs are unique, but asset codes are not: ticker collisions and wrapped/network-specific assets must remain representable.
- Instrument registration requires both referenced asset IDs to exist.
- Stable IDs are immutable mappings: exact re-registration is idempotent; conflicting metadata under an existing ID is rejected without mutation.
- Listing registration requires a known canonical instrument and matching broad product kind (`Spot` or `Derivative`). Exact exchange/symbol/product uniqueness remains enforced by `ListingCatalog`.
- Keep provider-native IDs, alias resolution, lifecycle history, persistence, and concurrency outside this in-memory domain type.

## Consequences

- Domain-level referential integrity is checked before listings become visible.
- The catalog is deterministic and provider-neutral, but is not a durable or concurrent shared registry.
- Asset code collisions remain valid and must be resolved through explicit identity mappings, never ticker heuristics.
- Future persistence adapters can load validated records through the same registration operations.
