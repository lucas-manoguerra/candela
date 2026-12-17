# Candela

Candela is a cross-platform, native desktop market-analysis workstation being developed in Rust with GPUI as its selected UI framework.

> **Status:** early development. The native GPUI desktop shell, initial chart panel, canonical market-reference bootstrap, provider-neutral instrument-discovery pipeline, and isolated Bybit V5 Inverse REST transport are implemented. The chart panel still uses deterministic synthetic data, and Bybit discovery is not configured at application startup; this is not yet a live market-data workstation.
>
> **Product scope:** read-only market analysis, charting, indicators, drawing tools, watchlists, and local workspaces. No order execution, broker connections, paper trading, replay, community features, or Candela user accounts are planned for the initial product. See [ADR-0030](docs/decisions/0030-native-local-first-product-boundary.md) and [ADR-0031](docs/decisions/0031-analysis-only-product-scope.md).

## Project goals

- A responsive desktop market-analysis experience with professional charting and market-data workflows.
- Read-only market-data integrations and clear boundaries between application composition, domain behavior, UI, and persistence.
- Local-first workspaces that open without registration, sign-in, or a mandatory hosted service.
- Safe, maintainable Rust with explicit error handling and minimal unnecessary dependencies.
- Independent evolution of the native `candela-chart` library.

## Repository layout

~~~text
.
|-- .github/
|-- crates/
|   |-- candela-app/           # Executable composition root and GPUI application
|   |-- candela-domain/        # Framework- and provider-independent domain types
|   |-- candela-ingestion/     # Provider-neutral metadata discovery and ingestion contracts
|   |-- candela-provider-bybit/ # Isolated Bybit V5 REST transport adapter
|   |-- candela-storage/       # SQLite-backed durable trade-event infrastructure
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

The `candela-app` executable starts a native GPUI window with the initial workspace and a chart panel. The panel consumes the independent `candela-chart` renderer through an application-owned adapter and currently displays deterministic synthetic OHLC data; provider-backed selection and historical/live chart data are not yet connected. See [ADR-0033](docs/decisions/0033-native-gpui-desktop-shell.md).

The `candela-domain` crate currently provides:

- Instrument identity and listing primitives (`InstrumentId`, `Symbol`, `VenueId`, and `Instrument`).
- Time-based aggregation intervals (`Timeframe`, `FixedInterval`, `CalendarInterval`, and `CalendarUnit`). Fixed intervals represent elapsed durations; calendar intervals preserve calendar units and defer timezone/session alignment to a dedicated market-calendar policy.
- Exact financial values (`Price`, `Volume`, `Ohlc`, and `Ohlcv`) use decimal arithmetic for domain values. Prices may be negative; volume is non-negative and checked when added. Explicit `to_f64_lossy` conversions are reserved for presentation adapters and must not feed back into financial calculations.
- Timestamped market bars (`MarketTimestamp`, `BarTime`, `MarketBar`, and `MarketBarSeries`) distinguish absolute UTC instants from local trading dates and enforce ordered, homogeneous time-series membership. Date-only coordinates are never implicitly converted to midnight in a timezone.
- Raw trade observations (`MarketTrade`, `TradeSequence`, and `MarketTradeSeries`) are instrument-scoped and ordered by UTC timestamp plus a stable sequence tie-breaker, including when multiple trades share one timestamp.
- Batch trade aggregation (`MarketTradeAggregator`) resolves every trade against a `MarketCalendar` and emits exact OHLCV bars. Fixed intervals align independently to each session start; calendar intervals align to the session start trading date. Out-of-session trades are rejected by default, with explicit opt-in ignore behavior; empty buckets are not synthesized.
- Incremental fixed-interval aggregation (`MarketTradeStreamAggregator`) maintains at most one open bar per instrument, accepts strictly ordered `(timestamp, sequence)` trades, publishes snapshots, and finalizes bars through monotonic event-time watermarks or explicit stream closure. Calendar intervals and historical trade corrections are intentionally outside this initial streaming contract.
- Trade lifecycle and OHLCV projection (`MarketTradeLedger`, `MarketTradeProjection`) apply revisioned new/corrected/cancelled events, retain tombstones, and atomically rebuild bars after corrections. Batch replay validates intermediate lifecycle/order-key state and materializes the active series once. See [ADR-0019](docs/decisions/0019-stable-trade-identity-and-lifecycle-events.md), [ADR-0020](docs/decisions/0020-transactional-market-trade-ledger.md), and [ADR-0021](docs/decisions/0021-transactional-correction-aware-ohlcv-projection.md).
- Timezone-aware recurring sessions (`TimeZoneId`, `LocalTime`, `TradingDays`, and `SessionTemplate`). Session boundaries are resolved for concrete dates with explicit daylight-saving disambiguation; overnight and full-day sessions are supported.
- Weekly market calendars (`MarketCalendar`) compose multiple session templates in one timezone, reject recurring overlaps (including overnight and week-boundary conflicts), and resolve each trading date into UTC-ordered session intervals. Date-specific overrides (`TradingDate`, `MarketDateOverride`, and `OverrideSession`) support full-day closures and replacement schedules for delayed opens, early closes, and exceptional sessions. `period_containing` aligns calendar intervals to stable local civil-date ranges (ISO Monday weeks; epoch-anchored day, month, quarter, and year groups); callers resolve actual open sessions separately. `TradingPeriod::dates` lazily iterates the half-open range without allocating a date list. `MarketCalendar::sessions_in` lazily resolves effective sessions in that range, applying date overrides and surfacing resolution errors without collecting the entire period. `session_containing` resolves an absolute UTC instant against the calendar timezone, checks the local date and preceding date for overnight sessions, and returns the original session start date with half-open `[start, end)` membership.
- Ordered watchlists (`WatchlistId`, `WatchlistName`, and `Watchlist`) keyed by stable `InstrumentId` values, with duplicate-free membership and explicit display order.

Jiff is used internally for IANA timezone lookup, Gregorian date validation, DST-aware conversion, and UTC timestamps. Its types are not exposed by the domain API. `rust_decimal` is similarly hidden behind `Price` and `Volume`; conversion to `f64` is explicitly lossy and reserved for presentation. The domain provides explicit date-specific closures and replacement schedules, but does not include exchange holiday datasets, recurring holiday rules, exchange identifiers, or external calendar-data provenance. A closure suppresses sessions starting on that date but does not cancel an overnight session started on the preceding date. See [ADR-0007](docs/decisions/0007-timezone-aware-trading-sessions.md), [ADR-0008](docs/decisions/0008-weekly-market-calendar-composition.md), [ADR-0009](docs/decisions/0009-date-specific-market-calendar-overrides.md), [ADR-0010](docs/decisions/0010-calendar-timeframe-period-alignment.md), [ADR-0011](docs/decisions/0011-lazy-market-session-period-iteration.md), [ADR-0012](docs/decisions/0012-exact-decimal-market-values.md), [ADR-0013](docs/decisions/0013-timestamped-market-bars.md), [ADR-0014](docs/decisions/0014-ordered-market-bar-series.md), [ADR-0015](docs/decisions/0015-ordered-market-trade-observations.md), and [ADR-0016](docs/decisions/0016-market-calendar-session-lookup.md).

## Market-data integration status

`candela-ingestion` contains provider-specific market-instrument metadata normalizers and canonical discovery adapters, plus provider-neutral discovery query, pagination, snapshot-assessment, and atomic catalog-application contracts. `candela-provider-bybit` owns the Bybit V5 Inverse instruments-info REST transport; `candela-app` composes it with a bounded background worker and the application-owned catalog runtime. The embedded, provenance-bearing reference manifest currently seeds three canonical assets, three Bybit market-metadata bindings, and two Bybit Inverse perpetual instruments. These are curated identity records, not runtime exchange listings or proof of live connectivity. Bybit discovery is not configured at desktop startup, so no live provider feed or market-data readiness is implied.

Provider trade-event ingestion remains a separate, not-yet-integrated pipeline. Storage already provides durable provider-message inbox deduplication and per-instrument fallback sequence allocation, committed atomically with canonical journal events and validated during recovery. What remains unimplemented is provider execution transport and normalization, canonical identity/revision/order coordination, and end-to-end provider integration. These storage guarantees do not by themselves establish end-to-end exactly-once ingestion or provider ordering guarantees.

## Durable storage

The `candela-storage` crate provides an append-only SQLite journal and `SqliteMarketTradeProjection` to commit normalized trade lifecycle events before publishing in-memory state. Startup replays the journal to reconstruct the ledger and OHLCV bars. An OS-level advisory lock prevents multiple live coordinators for the same instrument. Exact decimals and full-width timestamp/sequence values are stored as text. See [persistence architecture](docs/architecture/persistence.md) and [ADR-0022](docs/decisions/0022-durable-trade-event-journal-and-recovery.md).

The domain types deliberately do not depend on GPUI, market-data providers, network protocols, or persistence; `candela-storage` is a separate adapter crate. See the [architecture overview](docs/architecture/overview.md), [ADR-0004](docs/decisions/0004-domain-crate-and-instrument-identity.md), [ADR-0005](docs/decisions/0005-timeframe-semantics.md), [ADR-0006](docs/decisions/0006-watchlist-domain-model.md), [ADR-0007](docs/decisions/0007-timezone-aware-trading-sessions.md), [ADR-0008](docs/decisions/0008-weekly-market-calendar-composition.md), and [ADR-0009](docs/decisions/0009-date-specific-market-calendar-overrides.md).

## Requirements

- Rust 1.100.1 or newer (MSRV); local development uses the stable toolchain (see `rust-toolchain.toml`).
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
- [Persistence architecture](docs/architecture/persistence.md)
- [Development setup](docs/development/setup.md)
- [Initial roadmap](docs/roadmap.md)
- [ADR-0075: Application ownership and canonical market reference-data bootstrap](docs/decisions/0075-market-catalog-ownership-and-reference-data-bootstrap.md)
- [GPUI dependency evaluation](docs/research/gpui-evaluation.md)
- [ADR-0032: GPUI 0.3.0 version selection](docs/decisions/0032-gpui-0-3-0-version-selection.md)
- [Supercharts capability matrix](docs/product/supercharts-capability-matrix.md)
- [ADR-0001: Initial workspace boundaries](docs/decisions/0001-workspace-boundaries.md)
- [ADR-0002: GPUI dependency policy](docs/decisions/0002-gpui-dependency-policy.md)
- [ADR-0003: Error handling and observability](docs/decisions/0003-error-handling-and-observability.md)
- [ADR-0004: Domain crate and instrument identity](docs/decisions/0004-domain-crate-and-instrument-identity.md)
- [ADR-0005: Timeframe semantics](docs/decisions/0005-timeframe-semantics.md)
- [ADR-0006: Watchlist domain model](docs/decisions/0006-watchlist-domain-model.md)
- [ADR-0007: Timezone-aware trading sessions](docs/decisions/0007-timezone-aware-trading-sessions.md)
- [ADR-0008: Weekly market calendar composition](docs/decisions/0008-weekly-market-calendar-composition.md)
- [ADR-0009: Date-specific market calendar overrides](docs/decisions/0009-date-specific-market-calendar-overrides.md)
- [ADR-0010: Calendar timeframe period alignment](docs/decisions/0010-calendar-timeframe-period-alignment.md)
- [ADR-0011: Lazy market-session period iteration](docs/decisions/0011-lazy-market-session-period-iteration.md)
- [ADR-0012: Exact decimal financial market values](docs/decisions/0012-exact-decimal-market-values.md)
- [ADR-0013: Timestamped market bars and separate time domains](docs/decisions/0013-timestamped-market-bars.md)
- [ADR-0014: Ordered market-bar series contract](docs/decisions/0014-ordered-market-bar-series.md)
- [ADR-0015: Ordered market trade observations](docs/decisions/0015-ordered-market-trade-observations.md)
- [ADR-0016: Market-calendar session lookup](docs/decisions/0016-market-calendar-session-lookup.md)
- [ADR-0017: Session-aware trade-to-OHLCV aggregation](docs/decisions/0017-session-aware-trade-aggregation.md)
- [ADR-0018: Incremental fixed-interval trade aggregation](docs/decisions/0018-incremental-fixed-trade-aggregation.md)
- [ADR-0019: Stable trade identity and lifecycle events](docs/decisions/0019-stable-trade-identity-and-lifecycle-events.md)
- [ADR-0020: Transactional market-trade lifecycle ledger](docs/decisions/0020-transactional-market-trade-ledger.md)
- [ADR-0021: Correction-aware OHLCV projection](docs/decisions/0021-transactional-correction-aware-ohlcv-projection.md)
- [ADR-0022: Durable trade-event journal and recovery](docs/decisions/0022-durable-trade-event-journal-and-recovery.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)

## Related project

The native charting engine is developed independently in [`candela-chart`](https://github.com/lucas-manoguerra/candela-chart).

## License

No license has been selected yet. Until a license is approved and added, all rights are reserved; public visibility does not grant permission to reuse this code.
