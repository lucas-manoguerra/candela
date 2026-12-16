# ADR-0074: First provider REST transport boundary

- Status: Accepted
- Date: 2026-12-15

## Context

The provider-neutral ingestion crate now contains deterministic query contracts, validated provider pages, canonical discovery mapping, and snapshot traversal coordination. The Bybit V5 Inverse instruments-info operation is the first concrete discovery workflow ready to cross a network boundary.

The accepted ingestion architecture (ADR-0023) requires transport, provider normalization, and ingestion coordination to remain separate. In particular, network code must not enter `candela-domain`, `candela-storage`, or the deterministic state machines in `candela-ingestion`. The first transport must also avoid prematurely introducing a generic multi-provider HTTP framework.

The workspace minimum supported Rust version is 1.100.1 and the desktop application targets Windows, macOS, and Linux.

## Decision

### Provider boundary

- Introduce a focused `candela-provider-bybit` crate when implementing the first Bybit transport. This is justified by the concrete provider-specific network dependency and lifecycle; do not create empty crates for providers without an implemented transport.
- The dependency direction is one-way: `candela-provider-bybit` may depend on `candela-ingestion`; the ingestion, domain, and storage crates must not depend on the provider crate or an HTTP library. `candela-app` may compose the provider client later.
- Keep the HTTP client private to the provider crate. Do not expose `ureq`, HTTP request/response types, or transport-specific errors across the provider API.
- The first public operation is intentionally narrow: execute one `MarketDiscoveryPreparedPageRequest` for Bybit V5 Inverse instruments-info and return a `BybitInverseInstrumentsPage` only after HTTP and provider-page validation succeed.
- The caller remains responsible for recording the validated page in the snapshot coordinator and for applying any normalized discovery batch to the catalog. Fetching a page must never advance a cursor or mutate a catalog.

### HTTP client selection

Select `ureq` 3.6.x with its Rustls TLS backend for the first public REST client.

The selection is based on the current synchronous discovery core and the first read-only REST operation:

- `ureq` provides a blocking API and a reusable `Agent` connection pool without introducing an async runtime into the provider boundary.
- It supports explicit global, per-call, connection, and response timeouts. The client must configure finite budgets rather than inherit the library's unbounded defaults.
- Its pure-Rust implementation and Rustls backend avoid a platform-specific OpenSSL dependency. The crate's declared MSRV is Rust 1.85, below the workspace MSRV of 1.100.1.
- The crate is dual licensed MIT OR Apache-2.0. Disable unneeded default features such as gzip unless a measured provider requirement justifies them. Prefer the operating-system certificate verifier where supported and explicitly configure the trust-root policy. Never disable TLS verification. If bundled roots are selected instead, document and maintain their update cadence.
- A blocking request must never run on the GPUI/UI thread. Application composition must dispatch it through a bounded background worker boundary, consistent with ADR-0023.
- The selected Rustls-based implementation is suitable for the Windows, macOS, and Linux desktop targets without requiring a platform-specific OpenSSL installation. The endpoint override enables local mock-server tests without live exchange access; the same typed request and response validation path is used in tests and production.

### Alternatives considered

| Option | Assessment |
| --- | --- |
| `reqwest` 0.13.x | Mature and ergonomic, with async and blocking APIs and Rustls support. Its async API is Tokio-based and brings a larger general-purpose feature surface. The blocking API would still require careful placement off the UI thread. Reconsider if the application adopts a shared Tokio runtime or needs broader async HTTP capabilities. |
| `hyper` 1.x directly | Offers lower-level control but requires explicit connector/TLS composition and more protocol plumbing. It is unnecessary for one ordinary REST endpoint and would create maintenance work without a current requirement. |
| `ureq` 3.6.x | Selected. Its synchronous model matches the initial deterministic page workflow, reusable Agent, explicit timeout controls, Rustls support, and MSRV compatibility without selecting an async runtime. |


### Initial transport contract

The first client implementation must:

1. Accept only a prepared request that `BybitInverseInstrumentsPageQuery::from_prepared` recognizes.
2. Serialize the typed query's parameters using the HTTP client's URL encoder; never concatenate cursor values into a URL manually or encode them twice.
3. Use the documented public Bybit V5 REST host by default and allow an explicit endpoint override for deterministic local tests. Production configuration must use HTTPS.
4. Apply finite global and connection/response timeouts and a bounded response-body size.
5. Distinguish invalid prepared queries, transport failures (including timeout/TLS/connect/read), non-success HTTP status, response-body decoding/size failures, and provider page-validation failures.
6. Return the validated page without mutating the coordinator, cursor, catalog, or application state.

The client should reuse one configured `Agent` across requests. It must not log raw response bodies, opaque cursors, credentials, or unredacted request URLs.

### Explicitly deferred

The first transport does not implement automatic retries, rate-limit scheduling, concurrency control, authentication, WebSockets, historical trade backfill, other Bybit market categories, generic cross-provider request abstractions, durable snapshot storage, or absence-based reconciliation. Each requires its own provider contract and tests. A failed request leaves the prepared cursor unconsumed; callers may decide whether and when to prepare and retry a page.

## Consequences

- The pure ingestion coordinator and provider normalizers remain usable without network access or a runtime.
- The first network dependency is isolated to a focused provider crate and can evolve independently from domain/storage.
- Blocking I/O is an explicit application scheduling concern; no network operation may execute on the UI thread.
- The initial client is deliberately narrow. Additional provider endpoints should be added only with their own typed request/response contracts and should not turn this crate into a generic transport framework.

## Validation

The first transport implementation must include local mock-server tests for exact query serialization (including opaque cursors), successful validated pages, API-level errors, non-success HTTP statuses, malformed JSON, mismatched lifecycle status, timeout, response-size limits, and proof that fetching does not advance coordinator state.

## References

- [ADR-0023: Provider-neutral market-data ingestion boundary](0023-provider-neutral-market-data-ingestion.md).
- [Market discovery snapshot coordination](../specifications/market-discovery-snapshot-coordination.md).
- [ureq 3.6.0 documentation](https://docs.rs/ureq/3.6.0/ureq/).
- [ureq 3.6.0 package manifest and MSRV](https://docs.rs/crate/ureq/3.6.0/source/Cargo.toml.orig).
- [reqwest 0.13.5 documentation](https://docs.rs/reqwest/0.13.5/reqwest/).
- [reqwest 0.13.5 package manifest and MSRV](https://docs.rs/crate/reqwest/0.13.5/source/Cargo.toml.orig).
- [hyper client TLS connector guidance](https://hyper.rs/guides/client/configuration/).
