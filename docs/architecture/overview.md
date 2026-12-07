# Architecture overview

## Product boundary

`candela` is the cross-platform desktop trading application. It owns application composition, desktop lifecycle, user workflows, market-data integration, and adapters to reusable capabilities such as `candela-chart`.

The charting engine is maintained in the independent `candela-chart` repository. The application must consume its stable public API rather than duplicate chart-domain or rendering logic.

## Initial structure

- `crates/candela-app`: desktop application entry point and future GPUI composition root.
- `docs/architecture`: architecture boundaries and diagrams.
- `docs/decisions`: accepted architectural decisions and their consequences.

The workspace intentionally starts with one crate. Additional crates will be introduced only when a stable responsibility or dependency boundary justifies the maintenance cost.

## Dependency direction

The application composition root may depend on core capabilities and infrastructure adapters. Domain rules must not depend on GPUI, network clients, persistence implementations, or platform-specific APIs. External integrations should be isolated behind small interfaces owned by the consuming domain.

## Error handling and observability

The executable composition root owns the global `tracing-subscriber` setup and uses `anyhow` for startup/workflow error context. Reusable domain APIs retain concrete error types (typically derived with `thiserror`). Libraries must never install a global subscriber. See [ADR-0002](../decisions/0002-error-handling-and-observability.md).

## Current status

This is a compiling workspace bootstrap, not a functional trading terminal. GPUI integration, market-data providers, persistence, order routing, and chart integration are intentionally not represented by placeholder implementations. Each will be introduced through a focused design and tested change.
