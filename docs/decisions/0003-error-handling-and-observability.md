# ADR-0003: Application error handling and observability

- Status: Accepted
- Date: 2026-12-07

## Context

Candela is an executable desktop application that will coordinate UI lifecycle, market-data providers, persistence, and other fallible infrastructure. These workflows need contextual error reporting and structured diagnostics. The independent `candela-chart` library must remain usable by hosts with different logging and error-reporting policies.

## Decision

- Use `anyhow` for application-boundary error propagation and contextual chains. Domain and reusable library APIs must return concrete error types rather than `anyhow::Error`.
- Use `tracing` for structured events and spans across application workflows.
- Configure `tracing-subscriber` only in the executable composition root. The initial bootstrap uses formatted output, an `RUST_LOG`-compatible `EnvFilter`, and an `info` fallback.
- Do not install global subscribers from reusable libraries or lower-level domain modules.
- Use `thiserror` for concrete domain/infrastructure error types when those types are introduced; do not add a blanket error abstraction before a domain needs one.

## Consequences

- Startup diagnostics are structured and filterable without coupling the application to a logging backend.
- `RUST_LOG=debug` can increase diagnostic verbosity during development.
- Error context is added at workflow boundaries, while lower-level errors retain their typed identity.
- The initial app bootstrap demonstrates the composition-root setup; future services must add contextual errors and spans around meaningful workflows, not every trivial function.
