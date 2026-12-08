# Changelog

All notable changes to this project will be documented here.

## Unreleased

- Raise the workspace MSRV to Rust 1.100.1 and upgrade `rusqlite` to 0.43.0 with patched bundled SQLite 3.54.1. CI now validates both the MSRV and latest stable Rust, audits dependency advisories/licenses, and tests the bundled SQLite security baseline.

- Add `candela-storage` with an append-only SQLite lifecycle-event journal and `SqliteMarketTradeProjection`. WAL/FULL durability, typed event columns, exact decimal text, full-width integer preservation, duplicate idempotency, schema-version checks, per-instrument writer locks, and deterministic batch startup replay keep the durable journal authoritative while rebuilding OHLCV views.

- Defined the provider-neutral market-data ingestion boundary and its identity, ordering, deduplication, and durability requirements (ADR-0023). No provider integration is claimed yet.

- Add `MarketTradeProjection`, which stages revisioned trade lifecycle events and rebuilds the full OHLCV materialization before atomically publishing either view. Corrections can move trades between buckets, cancellations remove empty bars, exact replay avoids redundant aggregation, and aggregation failures roll back ledger and bars together.

- Add an instrument-scoped transactional `MarketTradeLedger` that applies revisioned trade lifecycle events, preserves cancellation tombstones, enforces provider-source identity uniqueness, rejects duplicate active order keys, and atomically publishes the rebuilt ordered trade series. Provider event deduplication remains deferred; correction-aware OHLCV materialization is provided by `MarketTradeProjection` (ADR-0021).

- Define canonical market-trade identity separately from ordering sequence, optional provider/feed-scoped external identity, non-zero lifecycle revisions, and explicit new/corrected/cancelled event values. The transactional ledger applies lifecycle changes; `MarketTradeProjection` (ADR-0021) keeps the OHLCV materialization transactionally consistent.

- Add append-only incremental fixed-interval trade aggregation with one open-bar accumulator, ordered trade validation, event-time watermark finalization, explicit stream closure, and bounded memory. Calendar intervals and trade corrections remain deferred.

- Add deterministic batch `MarketTradeAggregator` to construct exact OHLCV bars from ordered trades. Fixed intervals reset alignment at each resolved session start; calendar intervals group by aligned periods using the session start date, including overnight sessions. Out-of-session trades are rejected unless ignore behavior is explicitly requested. No gaps are synthesized.

- Add `MarketCalendar::session_containing` for timezone-aware UTC instant lookup, including overnight sessions, and expose each resolved session's local start date. Session membership is half-open (`[start, end)`).

- Add exact-decimal `MarketTrade` observations and instrument-scoped `MarketTradeSeries`, ordered by UTC timestamp plus stable sequence for deterministic equal-timestamp events.

- Add `MarketBarSeries` with timeframe-derived time domains, transactional bulk replacement, latest-bar append/replace, and explicit historical correction insertion.

- Add `MarketTimestamp`, separate UTC timestamp and local trading-date `BarTime` domains, and `MarketBar` composition over exact OHLCV values.

- Add exact decimal `Price`, non-negative `Volume`, validated `Ohlc`, and `Ohlcv` market-data values with checked volume addition and explicitly lossy chart-presentation conversions.

- Add calendar-aligned `TradingPeriod` boundaries for day, ISO-week, month, quarter, and year intervals, using deterministic epoch anchors and keeping session resolution separate. Add lazy date iteration over the resulting half-open ranges. Add `MarketCalendar::sessions_in` to lazily resolve effective sessions across a period, preserving date overrides and surfacing resolution errors.

- Add validated date-specific market-calendar closures and replacement session schedules, with explicit DST policies and overnight-boundary semantics.

- Add `MarketCalendar` to compose recurring session templates in a shared timezone, reject weekly overlaps including overnight/week-boundary conflicts, and resolve sessions in UTC order.

- Add timezone-aware recurring trading sessions with IANA timezone validation, weekday schedules, overnight/full-day windows, and explicit DST gap/fold disambiguation.
- Add Jiff 1.1.0 as a private domain implementation dependency, configured for desktop timezone database lookup and compatible with the Rust 1.85 MSRV.
- Add ordered, duplicate-free watchlists keyed by stable `InstrumentId`, with validated names and atomic reorder operations.
- Add validated fixed-duration and calendar-based timeframe types to `candela-domain` without conflating calendar units with elapsed seconds.
- Reassess GPUI using the official gpui.rs documentation and Zed upstream source; confirm that the official `gpui` crate is published while `gpui_platform` is not available on crates.io. Keep production integration gated on a Windows/Linux proof-of-concept.
- Correct the GPUI dependency policy and document the distinction between the published crate, current upstream source, and the unpublished platform crate.
- Add the framework- and provider-independent `candela-domain` crate with validated instrument identity, symbol, venue, and instrument types.
- Document the instrument identity boundary and domain crate decision in ADR-0004.

The project is in its initial bootstrap phase; no released versions exist yet.
