# ADR-0075: Application ownership and bootstrap of canonical market reference data

- Status: Accepted
- Date: 2026-12-16

## Context

`MarketCatalog` is the domain aggregate for canonical assets and instruments, exchange asset-reference bindings, exchange listings, listing-status observations, and trading-rule histories. It is deliberately in-memory and enforces exact identity and consistency rules. It does not define where canonical identities come from, how they are curated, or who owns its lifetime.

The application composition root is `candela-app`, but the current GPUI shell does not own a market catalog. The application now has a Bybit Inverse discovery service and a transactional page-application boundary (PR #153); both require a caller-owned catalog. The discovery transport and coordinator must remain independent of canonical identity policy.

The existing identity decisions establish important constraints:

- ADR-0034 requires exact exchange-scoped asset-reference bindings to explicitly registered canonical `AssetId` values. Equal tickers and display names are not evidence of identity.
- ADR-0035 and ADR-0036 require explicit canonical Spot and fully specified Derivative instruments. Derivative equivalence depends on stable asset identities and complete economic terms.
- ADR-0058 requires Bybit Inverse mappings to resolve through explicit asset bindings and an already registered canonical derivative.
- ADR-0074 keeps provider transport isolated and requires blocking HTTP work to run away from the GPUI thread.

There is no universally authoritative global registry for every crypto asset and derivative contract, and an exchange's instrument endpoint describes that exchange's products rather than cross-exchange canonical identity. The current `candela-storage` capabilities persist trade-event journals and workspace state; they do not persist canonical reference data or the full `MarketCatalog`.

## Decision

### 1. Separate curated reference data from live market discovery

Treat canonical reference data and provider-discovered market state as distinct lifecycles, even though `MarketCatalog` currently aggregates both:

- **Curated reference data:** stable `AssetId` and `InstrumentId` records, canonical asset metadata, complete canonical Spot/Derivative definitions, and explicit `(Exchange, provider reference) -> AssetId` bindings.
- **Live market state:** exchange listings, listing status observations, and listing-scoped trading-rule snapshots produced by validated provider discovery.

Provider discovery may add or update only the live market state after it resolves against the curated reference data. It must not create canonical assets or instruments, mint canonical IDs, reassign an exchange asset reference, or decide cross-exchange equivalence.

### 2. The desktop application owns one authoritative runtime catalog

`candela-app` owns the lifetime of the single active `MarketCatalog` instance through a focused application-level catalog/runtime component. The executable composition root constructs that component and injects its narrow capabilities into application workflows.

The owner is not the GPUI shell or an individual panel. It is not a provider client, ingestion coordinator, storage adapter, or domain singleton. `candela-domain` continues to define and validate the catalog without knowing its owner or lifecycle.

The owner is the only mutation authority. Provider workflows submit validated discovery results through application services such as the transactional page-application boundary. Consumers receive read-only query capabilities or immutable, owned read snapshots; they do not receive `&mut MarketCatalog`, a mutable shared lock, or provider-specific types. Watchlists, chart panels, and other consumers retain stable IDs and request the required read model from the application boundary.

### 3. Canonical reference data is project-curated, versioned, and provenance-bearing

The initial canonical reference source is a project-maintained, review-controlled reference-data manifest shipped as a versioned application artifact. It is not synthesized from provider tickers or fetched opportunistically from whichever exchange is connected.

Every canonical record must carry a stable, explicitly assigned ID and enough provenance for a reviewer to audit the identity decision. Asset records must identify their source evidence; exchange bindings must identify the exact exchange-native reference and the evidence supporting its mapping; canonical derivative records must state all identity-defining economic terms and their supporting source evidence. A source URL or provider response can support a field, but does not by itself prove cross-exchange equivalence. Provenance is retained by the curated artifact and its application loader, not added to domain identity structs solely for this purpose; the domain remains independent of source registries and provenance formats.

Changes to IDs, canonical mappings, or reference metadata are reviewed changes to the curated manifest. Existing IDs are immutable; corrections must preserve identity or use an explicit future migration/replacement policy. Ambiguous, conflicting, or insufficiently sourced records are omitted and remain unresolved. The first implementation must not ship arbitrary demonstration identities or pretend that a ticker-derived seed is authoritative.

The manifest format and the exact record schema are implementation details for a follow-up issue. They must be versioned, validated as a complete input, and kept independent of provider wire DTOs.

### 4. Bootstrap fails closed and completes before discovery is enabled

Startup loads and validates the complete curated reference-data artifact into a fresh `MarketCatalog` candidate. It publishes the catalog only after every asset, binding, and canonical instrument has registered successfully and all cross-record references are valid.

A missing, unsupported, malformed, ambiguously mapped, or conflicting reference-data artifact is a bootstrap failure. The application must report a diagnostic and keep market discovery disabled; it must not silently substitute an empty catalog, partially publish records, or guess missing identities. Non-market workspace functionality may remain available if it does not depend on the catalog.

Provider discovery starts only after successful bootstrap. A provider page that cannot resolve against the curated catalog remains unapplied and must follow the existing explicit failure-resolution path.

### 5. Serialize mutation off the GPUI thread

Catalog mutation is single-writer and ordered. The application owner serializes bootstrap publication and subsequent discovery application so two provider workflows cannot concurrently publish candidates derived from stale catalog state.

Network transport remains on the bounded provider worker defined by ADR-0074. Mapping, batch application, and catalog publication run on an application background execution boundary, never in GPUI render methods or synchronous UI event handlers. GPUI receives immutable presentation snapshots or compact change notifications. No blocking mutex acquisition, network call, full-catalog clone, or provider parsing is permitted on the UI thread.

The first implementation should reuse the existing worker/background-executor capabilities and add concurrency machinery only when required by a concrete workflow. It must not introduce an unbounded queue or an additional general-purpose runtime solely to own the catalog.

### 6. Persistence is explicitly deferred

The curated manifest is the versioned source of canonical reference data for the initial implementation. The runtime `MarketCatalog`, provider listings, status observations, and trading-rule histories remain in-memory and are rebuilt by bootstrap plus discovery after restart.

Do not extend `candela-storage` or claim durable catalog/listing history in this phase. Durable reference-data revisions, user overrides, runtime listing/rules persistence, migration semantics, and atomic publication across database and memory require a separate decision with concrete recovery and provenance requirements. Existing trade-event persistence remains unchanged.

## Alternatives considered

| Alternative | Assessment |
| --- | --- |
| Let each provider own or seed its own catalog | Rejected. Provider endpoints cannot establish canonical cross-exchange identity, and multiple catalogs would diverge. |
| Infer canonical IDs from symbols, tickers, or display names | Rejected by ADR-0034/0035/0036; collisions and semantic differences make this unsafe. |
| Fetch canonical identity from the first connected exchange | Rejected. Exchange metadata describes venue-specific products and does not prove global asset or contract equivalence. |
| Make `MarketCatalog` a global domain singleton | Rejected. It hides lifecycle and mutation, harms test isolation, and couples domain to application runtime concerns. |
| Let GPUI shell/panels own and mutate the catalog | Rejected. UI lifetime and event handlers are not the domain/application ownership boundary and could run expensive work on the UI thread. |
| Persist the full catalog immediately in SQLite | Deferred. No current schema, provenance model, migration policy, or recovery contract exists for reference data and live listing histories. Adding persistence before those contracts would conflate curated identity with provider observations. |

## Consequences

- The application has one authoritative catalog owner while the domain remains framework- and provider-independent.
- Canonical identity is review-controlled and auditable; unresolved mappings remain unavailable rather than being guessed.
- Provider discovery is additive to explicitly curated reference data and cannot silently redefine canonical identity.
- Startup has an explicit fail-closed market-data state when reference data is unavailable or invalid.
- UI consumers cannot mutate catalog state and do not perform network or catalog-application work on the GPUI thread.
- Runtime market listings, status, and rules are not durable across restart in this phase; the application must communicate that limitation accurately.
- A curated manifest, its schema/loader, catalog owner implementation, and UI read-model integration require separate focused implementation issues.

## Explicitly deferred

- Selection or integration of an external universal crypto-asset/contract registry (none is assumed to exist).
- User-editable reference data, remote synchronization, automated identity matching, ticker aliases, and fuzzy resolution.
- Durable catalog snapshots, reference-data revision history in SQLite, runtime listing/rules persistence, and migration/reconciliation policies.
- Live GPUI market-data panels, watchlist symbol resolution, and automatic discovery startup.
- Multiple concurrent catalog writers, provider retry/rate-limit scheduling, and absence-based delisting.

## Validation requirements for implementation

- Manifest loading is deterministic, version-checked, and transactional; invalid records never partially publish.
- Tests cover missing/duplicate IDs, unknown asset references, conflicting exchange bindings, incomplete derivative terms, duplicate canonical identity, provenance validation, and unsupported manifest versions.
- Tests prove that discovery cannot mutate canonical reference records and that concurrent submissions are serialized without lost updates.
- GPUI smoke tests remain free of network or catalog bootstrap work on the UI thread.
- Restart behavior clearly distinguishes reloaded curated reference data from rediscovered, non-durable market state.

## References

- [ADR-0034: Explicit exchange-scoped asset identity bindings](0034-exchange-scoped-asset-identity-bindings.md)
- [ADR-0035: Canonical spot instrument identity](0035-canonical-spot-instrument-identity.md)
- [ADR-0036: Canonical derivative instrument identity](0036-canonical-derivative-instrument-identity.md)
- [ADR-0058: Bybit Inverse canonical discovery adapter](0058-bybit-inverse-canonical-discovery-adapter.md)
- [ADR-0074: First provider REST transport boundary](0074-first-provider-rest-transport-boundary.md)
- [Market discovery snapshot coordination](../specifications/market-discovery-snapshot-coordination.md)
