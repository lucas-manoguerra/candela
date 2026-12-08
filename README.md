# Candela

Candela is a cross-platform desktop trading terminal being developed primarily in Rust, with GPUI as the intended desktop UI framework.

> **Status:** early development. This repository contains the workspace and initial domain foundations; it is not yet a usable trading application.

## Project goals

- A responsive desktop trading experience with professional charting and market workflows.
- Clear boundaries between application composition, domain behavior, UI, and external integrations.
- Safe, maintainable Rust with explicit error handling and minimal unnecessary dependencies.
- Independent evolution of the native `candela-chart` library.

## Repository layout

~~~text
.
|-- .github/
|-- crates/
|   |-- candela-app/       # Executable composition root
|   |-- candela-domain/    # Framework- and provider-independent domain types
|-- docs/
|   |-- architecture/
|   |-- decisions/
|   |-- development/
|   |-- research/
|   |-- product/
|-- Cargo.toml
|-- rust-toolchain.toml
|-- README.md
~~~

## Domain foundation

The `candela-domain` crate currently provides:

- Instrument identity and listing primitives (`InstrumentId`, `Symbol`, `VenueId`, and `Instrument`).
- Time-based aggregation intervals (`Timeframe`, `FixedInterval`, `CalendarInterval`, and `CalendarUnit`). Fixed intervals represent elapsed durations; calendar intervals preserve calendar units and defer timezone/session alignment to a dedicated market-calendar policy.
- Timezone-aware recurring sessions (`TimeZoneId`, `LocalTime`, `TradingDays`, and `SessionTemplate`). Session boundaries are resolved for concrete dates with explicit daylight-saving disambiguation; overnight and full-day sessions are supported.
- Weekly market calendars (`MarketCalendar`) compose multiple session templates in one timezone, reject recurring overlaps (including overnight and week-boundary conflicts), and resolve each trading date into UTC-ordered session intervals.
- Ordered watchlists (`WatchlistId`, `WatchlistName`, and `Watchlist`) keyed by stable `InstrumentId` values, with duplicate-free membership and explicit display order.

Jiff is used internally for IANA timezone lookup, Gregorian date validation, and DST-aware conversion. Its types are not exposed by the domain API. The weekly schedule does not yet include exchange holidays, early closes, or exceptional-date overrides; these are planned as a separate calendar layer. See [ADR-0007](docs/decisions/0007-timezone-aware-trading-sessions.md) and [ADR-0008](docs/decisions/0008-weekly-market-calendar-composition.md).

These types deliberately do not depend on GPUI, market-data providers, network protocols, or persistence. See the [architecture overview](docs/architecture/overview.md), [ADR-0004](docs/decisions/0004-domain-crate-and-instrument-identity.md), [ADR-0005](docs/decisions/0005-timeframe-semantics.md), [ADR-0006](docs/decisions/0006-watchlist-domain-model.md), [ADR-0007](docs/decisions/0007-timezone-aware-trading-sessions.md), and [ADR-0008](docs/decisions/0008-weekly-market-calendar-composition.md).

## Requirements

- Stable Rust (see `rust-toolchain.toml`).
- Git.
- Windows 10/11 for the initial local development workflow. The product architecture is intended to remain multiplatform.

## Runtime diagnostics

The desktop executable initializes structured logging through `tracing-subscriber`. Set `$env:RUST_LOG="debug"` in PowerShell to enable debug-level diagnostics; the default filter is `info`.

## Build and test

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-targets --all-features
cargo test --workspace --all-targets --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo run -p candela-app
```

## Documentation

- [Architecture overview](docs/architecture/overview.md)
- [Development setup](docs/development/setup.md)
- [Initial roadmap](docs/roadmap.md)
- [GPUI dependency evaluation](docs/research/gpui-evaluation.md)
- [Supercharts capability matrix](docs/product/supercharts-capability-matrix.md)
- [ADR-0001: Initial workspace boundaries](docs/decisions/0001-workspace-boundaries.md)
- [ADR-0002: GPUI dependency policy](docs/decisions/0002-gpui-dependency-policy.md)
- [ADR-0003: Error handling and observability](docs/decisions/0003-error-handling-and-observability.md)
- [ADR-0004: Domain crate and instrument identity](docs/decisions/0004-domain-crate-and-instrument-identity.md)
- [ADR-0005: Timeframe semantics](docs/decisions/0005-timeframe-semantics.md)
- [ADR-0006: Watchlist domain model](docs/decisions/0006-watchlist-domain-model.md)
- [ADR-0007: Timezone-aware trading sessions](docs/decisions/0007-timezone-aware-trading-sessions.md)
- [ADR-0008: Weekly market calendar composition](docs/decisions/0008-weekly-market-calendar-composition.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)

## Related project

The native charting engine is developed independently in [`candela-chart`](https://github.com/lucas-manoguerra/candela-chart).

## License

No license has been selected yet. Until a license is approved and added, all rights are reserved; public visibility does not grant permission to reuse this code.
