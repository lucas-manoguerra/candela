# ADR-0030: Versioned exchange instrument trading rules

- Status: Accepted
- Date: 2026-12-08

## Context

Canonical assets, instruments, and exchange listings are now represented independently of provider payloads. The domain still needs the operational constraints that determine whether an order is valid for a particular listing. Those constraints differ between exchanges and between Spot and derivative products, and may change while a process is running.

A listing's operational rules must therefore be modeled separately from canonical instrument identity and from provider transport. A rule update must not rewrite the meaning of a previously observed snapshot.

## Decision

- Introduce exact decimal value types for price increments, quantity increments, optional minimum quantity, and optional minimum notional with explicit asset-code denomination. `Notional` is distinct from both `Price` and `Volume`; it reuses the existing private `rust_decimal` backend and adds no dependency.
- Require price and quantity increments to be strictly positive. Minimum quantity and minimum notional are non-negative and independently optional because providers/products do not expose a uniform filter in every market. Quantity uses the listing native unit (base quantity or contract count), and minimum notional carries an explicit asset-code denomination to avoid assuming quote currency for inverse contracts.
- Represent normalized trading lifecycle as `Unknown`, `PreLaunch`, `Trading`, `Suspended`, or `Delisted`. Unknown is explicit and must never be treated as permission to trade.
- Model each observation as an immutable `InstrumentTradingRules` snapshot tied to the full `InstrumentListing` key. The snapshot contains a non-zero listing-scoped revision and the UTC `observed_at` timestamp.
- Assign revisions at the application ingestion/catalog boundary. They are not provider sequence numbers and are not claimed to represent exchange-effective versions. A provider effective timestamp can be added separately when an adapter can source it reliably.
- Retain snapshots in the in-memory `MarketCatalog`. Exact replay of any retained revision is idempotent; conflicting reuse, stale revisions, unknown listings, and backwards observation time are rejected without replacing prior snapshots.
- Expose the current snapshot and oldest-first history through read-only references/iterators. Persistence and provider-specific normalization remain separate future work.
- Do not model display precision as a substitute for actual tick/step increments. Do not round or quantize values in the domain layer.

## Consequences

- Order validation can consume a stable, exact rule snapshot associated with the exact exchange/product listing.
- Rule changes preserve prior observations and can be audited or replayed deterministically within the in-memory catalog lifetime.
- `rust_decimal` remains encapsulated behind domain newtypes; no new numeric dependency is introduced.
- The in-memory history is not durable. A later storage task must persist listing identity, revision, observed timestamp, and the complete immutable snapshot atomically.
- Provider adapters must map raw status/filter semantics carefully and preserve unknown states instead of defaulting to `Trading`.

## Validation

Unit tests cover invalid increments and notional values, listing membership, exact replay, immutable history, revision conflicts, stale revisions, and observation-time regression. Workspace tests, formatting, Clippy, and documentation builds are required before review.
