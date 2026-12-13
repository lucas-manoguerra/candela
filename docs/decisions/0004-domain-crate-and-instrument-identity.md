# ADR-0004: Framework-independent application domain crate

- Status: Accepted
- Date: 2026-12-08

## Context

Candela needs domain concepts shared by desktop workflows, market-data adapters, persistence, and future integrations. These concepts must remain independent of GPUI, provider SDKs, transport protocols, and storage formats. The workspace previously contained only the executable crate, so placing reusable domain rules there would couple them to the application composition root.

Instrument identity also needs a clear distinction between a stable application-level identity and market-facing listing data. Symbols are not globally unique, can vary by venue, and may change; a venue identifier must not assume that every market uses ISO MIC codes.

## Decision

- Introduce `candela-domain` as a small workspace crate for framework- and provider-independent domain types.
- Keep `candela-app` as the executable composition root; it may depend on `candela-domain`, but the domain crate must not depend on the app.
- Model `InstrumentId` as an opaque, stable identifier supplied by an identity-resolution boundary. Do not generate IDs or infer identity from a symbol in this crate.
- Model `Symbol` as an exact, case- and punctuation-preserving market-facing string. Do not normalize it or assume global uniqueness.
- Model `VenueId` as an opaque venue identifier without constraining it to MIC or any provider's namespace.
- Allow an `Instrument` to have no single venue association.
- Reject empty values, surrounding whitespace, and control characters at construction boundaries.
- Use concrete typed errors (`thiserror`) and keep serialization, database mappings, network DTOs, and UI concerns outside this domain crate until their contracts are designed.

## Consequences

- Domain types can be tested and reused without bringing in desktop or provider dependencies.
- Symbol changes do not require changing an instrument's stable identity.
- Integrations remain responsible for mapping their external identifiers and venue codes into domain types.
- The current model intentionally does not define asset classes, contract specifications, tick sizes, currencies, trading sessions, or identifier-generation policy; those require separate domain decisions.
