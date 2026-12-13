# ADR-0001: Initial workspace boundaries

- Status: Accepted
- Date: 2026-12-07

## Context

Candela is a long-lived, cross-platform desktop trading application. Prematurely splitting every anticipated subsystem into a crate would create API and maintenance overhead before those boundaries are understood.

## Decision

Start with a Cargo workspace containing one application crate, `candela-app`. Keep the application entry point as the composition root. Introduce additional crates only when a cohesive responsibility, independent test surface, or dependency-isolation requirement is demonstrated.

Keep `candela-chart` as a separate repository and Rust package with its own release lifecycle. Integrate it through a versioned crate dependency after its public API and release policy are established.

GPUI remains the intended desktop UI framework. Its dependency and integration are deferred from this bootstrap until the exact release, supported platforms, build requirements, and license are validated.

## Consequences

- The initial workspace is small and immediately buildable.
- Module and crate boundaries can follow demonstrated domain responsibilities.
- The desktop UI is not yet implemented; this is explicit rather than hidden behind mock infrastructure.
- The chart engine can evolve and be tested independently.
