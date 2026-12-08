# Architecture overview

## Product boundary

`candela` is the cross-platform desktop trading application. It owns application composition, desktop lifecycle, user workflows, market-data integration, and adapters to reusable capabilities such as `candela-chart`.

The charting engine is maintained in the independent `candela-chart` repository. The application must consume its stable public API rather than duplicate chart-domain or rendering logic.

## Workspace structure

- `crates/candela-app`: executable entry point and future desktop composition root.
- `crates/candela-domain`: framework- and provider-independent application domain types.
- `docs/architecture`: architecture boundaries and diagrams.
- `docs/decisions`: accepted architectural decisions and their consequences.

The workspace adds crates only when a cohesive responsibility or dependency boundary justifies the maintenance cost. See [ADR-0001](../decisions/0001-workspace-boundaries.md) and [ADR-0004](../decisions/0004-domain-crate-and-instrument-identity.md).

## Dependency direction

The application composition root may depend on core capabilities and infrastructure adapters. Domain rules must not depend on GPUI, network clients, persistence implementations, or platform-specific APIs. External integrations should be isolated behind small interfaces owned by the consuming domain. `candela-domain` must not depend on `candela-app`.

## Initial instrument domain

`candela-domain::instrument` currently defines:

- `InstrumentId`: opaque, stable identity independent of a ticker.
- `Symbol`: exact market-facing symbol, preserving case and punctuation.
- `VenueId`: opaque venue identity, not restricted to MIC codes.
- `Instrument`: identity plus symbol and optional venue association.

These are validated value types, not provider DTOs. They do not perform symbol resolution, ID generation, normalization, serialization, or market-data access. The domain intentionally does not yet define asset classes, contract metadata, price precision, or trading calendars.

## Error handling and observability

The executable composition root owns the global `tracing-subscriber` setup and uses `anyhow` for startup/workflow error context. Reusable domain APIs retain concrete error types (typically derived with `thiserror`). Libraries must never install a global subscriber. See [ADR-0003](../decisions/0003-error-handling-and-observability.md).

## Current status

This is an evolving workspace foundation, not a functional trading terminal. GPUI integration, market-data providers, persistence, order routing, and chart integration are intentionally not represented by placeholder implementations. Each will be introduced through a focused design and tested change.
