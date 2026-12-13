# ADR-0006: Ordered watchlist domain model

- Status: Accepted
- Date: 2026-12-08

## Context

Candela needs user-defined watchlists that organize instruments independently of their display symbols
and market-data providers. Symbols are not globally unique and may change; watchlist membership must
therefore reference the stable `InstrumentId` introduced by the instrument domain model.

A watchlist also needs deterministic user-defined ordering for presentation and interaction. Duplicate
membership would create ambiguous UI behavior and complicate later persistence and synchronization.
The domain should own these invariants without taking dependencies on GPUI, storage, or provider APIs.

## Decision

- Add `candela_domain::watchlist` with opaque `WatchlistId`, validated `WatchlistName`, and `Watchlist`.
- Store membership as an ordered `Vec<InstrumentId>`. Do not store ticker symbols or provider DTOs as
  membership identity.
- Reject duplicate instrument identities within a watchlist.
- Preserve insertion order when adding and relative order when removing entries.
- Define move operations by their final zero-based index and reject out-of-range positions.
- Accept reordering only when the new sequence is an exact permutation of current membership. Invalid
  reorder requests leave the watchlist unchanged.
- Allow an empty watchlist and preserve the stable ID when its name changes.
- Reuse a private shared text-validation helper for non-empty, trimmed, control-character-free values.
- Keep ID generation, persistence, folders/groups, sharing, synchronization, provider resolution, and UI
  behavior outside this model until their contracts are designed.

## Consequences

- Watchlist membership remains stable across symbol changes and provider changes.
- The model guarantees uniqueness and deterministic display order without coupling the domain to the
  desktop UI.
- Membership and move operations use ordered-vector semantics; their linear cost is appropriate for the
  initial user-watchlist model. A different internal index should be introduced only if profiling
  demonstrates a real bottleneck.
- Persistence and synchronization adapters must preserve the stable watchlist ID and ordered instrument
  identity sequence.

## Validation

Integration tests cover identifier/name validation, add/duplicate behavior, remove semantics, movement,
exact-permutation reordering, atomic rejection of invalid orders, empty lists, and rename identity
preservation.
