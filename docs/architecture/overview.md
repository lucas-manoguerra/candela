# Architecture overview

## Product boundary

`candela` is the cross-platform desktop trading application. It owns application composition, desktop lifecycle, user workflows, market-data integration, and adapters to reusable capabilities such as `candela-chart`.

The charting engine is maintained in the independent `candela-chart` repository. The application must consume its stable public API rather than duplicate chart-domain or rendering logic.

## Workspace structure

- `crates/candela-app`: executable entry point, GPUI composition root, application workflows, and runtime ownership.
- `crates/candela-domain`: framework- and provider-independent application domain types.
- `crates/candela-ingestion`: provider metadata normalization/discovery adapters and provider-neutral discovery contracts; depends on the domain.
- `crates/candela-provider-bybit`: isolated Bybit V5 REST transport; depends on ingestion contracts and does not own catalog state.
- `crates/candela-storage`: SQLite-backed trade-event infrastructure adapters; depends on the domain, never the reverse.
- `docs/architecture`: architecture boundaries and diagrams.
- `docs/decisions`: accepted architectural decisions and their consequences.

The workspace adds crates only when a cohesive responsibility or dependency boundary justifies the maintenance cost. See [ADR-0001](../decisions/0001-workspace-boundaries.md) and [ADR-0004](../decisions/0004-domain-crate-and-instrument-identity.md).

## Dependency direction

The application composition root may depend on core capabilities and infrastructure adapters. Domain rules must not depend on GPUI, network clients, persistence implementations, or platform-specific APIs. External integrations should be isolated behind small interfaces owned by the consuming domain. `candela-domain` must not depend on `candela-app`.

## Canonical market reference data and catalog ownership

`candela-domain::instrument::MarketCatalog` is an in-memory consistency boundary, not the source of canonical identity. `candela-app` owns the lifetime of one authoritative runtime catalog. Its curated reference-data input contains stable canonical assets/instruments and exact exchange-scoped asset bindings; provider discovery contributes only listings, listing-status observations, and listing-scoped trading-rule snapshots. Canonical records are project-maintained, versioned, reviewed, and provenance-bearing. Missing or ambiguous identity remains unresolved; tickers and exchange metadata never create canonical IDs or prove cross-exchange equivalence.

The application catalog owner is the sole mutation authority. Consumers use read-only queries or immutable snapshots. Bootstrap is transactional and fails closed before discovery is enabled. Catalog mutation and provider mapping/application are serialized off the GPUI thread; the shell and panels do not own or mutate the catalog. The curated reference artifact is versioned with the application, while runtime listings/status/rules remain in-memory and are rediscovered after restart. Catalog persistence and remote reference-data synchronization are deferred. See [ADR-0075](../decisions/0075-market-catalog-ownership-and-reference-data-bootstrap.md).

## Initial instrument domain

`candela-domain::instrument` currently defines:

- `InstrumentId`: opaque, stable identity independent of a ticker.
- `Symbol`: exact market-facing symbol, preserving case and punctuation.
- `VenueId`: opaque venue identity, not restricted to MIC codes.
- `Instrument`: identity plus symbol and optional venue association.

These are validated value types, not provider DTOs. They do not perform symbol resolution, ID generation, normalization, serialization, or market-data access. Asset identity, canonical Spot/derivative instrument metadata, contract terms, and listing-scoped trading rules are modeled in the domain instrument/catalog modules; provider-specific normalization and canonical resolution remain outside the domain.

## Timeframe model

`candela-domain::timeframe` distinguishes elapsed-time intervals from calendar intervals:

- `FixedInterval` stores a positive `std::time::Duration` without losing subsecond precision.
- `CalendarInterval` stores a positive multiplier and a `CalendarUnit` (`Day`, `Week`, `Month`, `Quarter`, or `Year`).
- `Timeframe` keeps the two interval domains distinct.

The value model does not resolve timezone, exchange sessions, holidays, daylight-saving transitions, or calendar boundaries. Tick-, volume-, range-, and price-based bars are separate aggregation modes, not timeframes. See [ADR-0005](../decisions/0005-timeframe-semantics.md).

## Market calendar and recurring sessions

`candela-domain::market_calendar` defines a timezone-aware weekly session primitive:

- `TimeZoneId` validates an IANA timezone identifier.
- `LocalTime` represents a wall-clock boundary independently of any date or UTC offset.
- `TradingDays` defines the weekdays on which a session starts.
- `SessionTemplate` represents one same-day, overnight, or full-day recurring window.
- `DstDisambiguation` requires an explicit policy for local boundaries in DST gaps or folds.
- `ResolvedSession` exposes the concrete UTC interval as signed Unix nanoseconds.

Jiff is used internally for Gregorian date validation, IANA timezone lookup, and DST-aware resolution. The public domain API does not expose Jiff types. The workspace enables the zoneinfo and platform-bundled timezone database features without enabling system-local-time discovery. This module intentionally does not model holidays, early closes, special dates, split sessions, or exchange-specific rules yet. See [ADR-0007](../decisions/0007-timezone-aware-trading-sessions.md).

## Market calendar composition

`candela-domain::market_calendar::MarketCalendar` composes one or more weekly `SessionTemplate` values into a market schedule. All templates must share one IANA timezone. The constructor rejects empty schedules and recurring local-time overlaps across the complete weekly cycle, including overnight and Sunday-to-Monday boundaries; adjacent session windows are valid. `resolve_on` validates a three-day UTC timeline for the requested sessions and only those adjacent overnight windows that can overlap them, detecting DST-induced collisions before returning sessions whose local start date is the requested date, ordered by UTC start instant. `MarketCalendar::with_date_overrides` composes validated `TradingDate` overrides with the weekly schedule. `MarketDateOverride::closed` suppresses sessions starting on a date; `replace_sessions` replaces them with one-off `OverrideSession` windows. Replacement windows inherit the calendar timezone and carry explicit DST policies. Overrides do not cancel overnight sessions that began on the preceding date. Exchange holiday datasets, recurring holiday rules, exchange identifiers, and calendar data-source provenance/versioning remain outside this domain primitive. `MarketCalendar::period_containing` maps a local `TradingDate` and `CalendarInterval` to a half-open `TradingPeriod`. Day groups are anchored at 1970-01-01, week groups at ISO Monday 1970-01-05, and month/quarter/year groups at January 1970. Period alignment is independent of session availability; consumers resolve actual sessions date by date, so closures do not shift timeframe boundaries. `TradingPeriod::dates` provides lazy iteration over the half-open local-date range, avoiding an intermediate allocation for large periods. `MarketCalendar::sessions_in` composes this with per-date `resolve_on` calls and yields `Result<ResolvedSession, MarketCalendarResolutionError>`; it buffers only one date at a time and assigns overnight sessions to the period containing their local start date. `MarketCalendar::session_containing` locates the session for an absolute UTC timestamp by checking the timestamp's local date and the preceding date; this correctly attributes post-midnight trades to an overnight session's original local start date. `ResolvedSession::trading_date` exposes that start-date label. Membership is half-open (`[start, end)`), including the start instant and excluding the end. See [ADR-0008](../decisions/0008-weekly-market-calendar-composition.md), [ADR-0009](../decisions/0009-date-specific-market-calendar-overrides.md), [ADR-0010](../decisions/0010-calendar-timeframe-period-alignment.md), [ADR-0011](../decisions/0011-lazy-market-session-period-iteration.md), and [ADR-0016](../decisions/0016-market-calendar-session-lookup.md).
## Financial market values

`candela-domain::market_data` owns exact financial values: signed `Price`, non-negative `Volume`, validated `Ohlc`, and `Ohlcv`. The implementation uses `rust_decimal` behind private newtype storage; the third-party decimal type is not exposed through public APIs. The supported representation is bounded (96-bit coefficient, up to 28 fractional decimal digits), and out-of-range inputs are rejected instead of rounded. Volume addition is checked. `Price::to_f64_lossy` and `Volume::to_f64_lossy` are explicit presentation conversions only. The future adapter in `candela-app` may convert these values to `candela-chart`'s `f64` chart primitives; no financial calculation or persistence may use the converted values. Neither `candela-domain` nor `candela-chart` depends on the other. See [ADR-0012](../decisions/0012-exact-decimal-market-values.md).

## Timestamped market bars

`candela-domain::market_data::MarketBar` combines a validated `Ohlcv` value with a `BarTime` that identifies the intraday bar start or the date-only trading-date label. `BarTime::UtcTimestamp` carries a nanosecond-precision absolute `MarketTimestamp`; `BarTime::TradingDate` carries the existing validated local `TradingDate` without assigning a timezone or midnight instant. The domains are only comparable within themselves. `MarketBar` deliberately excludes instrument identity and timeframe, which belong to a containing series, and does not aggregate or reorder data. The future `candela-app` adapter maps these domain coordinates to `candela-chart::TimePoint` without a crate dependency between domain and chart. See [ADR-0013](../decisions/0013-timestamped-market-bars.md).

## Market-bar series

`MarketBarSeries` binds one `InstrumentId` and one `Timeframe` to a strictly ordered `Vec<MarketBar>`. Fixed-duration timeframes require UTC timestamp coordinates; calendar timeframes require local trading-date coordinates. `update_latest` appends newer bars or replaces the current latest bar at the same coordinate, while `update_historical` supports explicit backfills/corrections through binary search and O(n) vector insertion. `replace_all` validates the complete dataset transactionally. The series does not fill gaps or aggregate raw observations. See [ADR-0014](../decisions/0014-ordered-market-bar-series.md).

## Market-trade observations

`MarketTrade` stores an absolute UTC execution timestamp, exact decimal price/volume, and a stable `TradeSequence` tie-breaker. `MarketTradeSeries` is instrument-scoped and orders observations lexicographically by timestamp and sequence, allowing deterministic ordering when multiple executions share a timestamp. A private ordered-vector helper is shared with `MarketBarSeries`; raw trades remain timeframe-independent and are not aggregated in this container. Provider-specific IDs, conditions, cancellation protocols, and session filtering remain outside the domain primitive. See [ADR-0015](../decisions/0015-ordered-market-trade-observations.md).

## Incremental trade aggregation

`MarketTradeStreamAggregator` is separate from the batch `MarketTradeAggregator`. One instance is bound to one instrument, one market calendar, and one positive fixed interval. It retains only the last accepted `(timestamp, sequence)` key, an optional event-time watermark, and at most one open bar accumulator. `push_trade` requires strictly increasing keys, rejects trades older than the watermark, and returns a finalized prior bar when a later bucket begins plus a snapshot of the new/current bar. Out-of-session handling is explicit and ignored trades still advance the accepted source key. `advance_watermark` is monotonic and finalizes an open bar when its effective exclusive end (the earlier of nominal bucket end and resolved session end) is at or before the watermark. `finish` explicitly closes the stream and emits the remaining open bar. Volume remains exact and checked; a failed trade update does not mutate the accumulator. The watermark is an upstream completeness assertion, not a wall-clock timer. The initial API intentionally excludes calendar intervals, historical corrections/cancellations, provider trade IDs, replay deduplication, and storage. See [ADR-0018](../decisions/0018-incremental-fixed-trade-aggregation.md).

## Trade-to-OHLCV aggregation

`MarketTradeAggregator` is a stateless batch domain service that borrows a `MarketCalendar`, consumes an ordered `MarketTradeSeries` and a `Timeframe`, and returns a new `MarketBarSeries` for the same instrument. Every trade is resolved through `MarketCalendar::session_containing`; the session interval is half-open. Fixed-duration buckets are aligned to each resolved session start using checked integer nanosecond arithmetic, so alignment resets after session breaks and follows actual UTC instants across DST changes. Calendar buckets use `period_containing` with the resolved session start date, ensuring post-midnight trades remain attributed to their overnight session. Open and close follow timestamp/sequence order, high and low use exact decimal comparisons, and volume uses checked decimal addition. Out-of-session trades fail the default operation; callers may explicitly select `OutOfSessionTradePolicy::Ignore`. Only non-empty buckets are emitted. The batch API does not define streaming revisions, late-trade handling, watermarks, or provider correction semantics. See [ADR-0017](../decisions/0017-session-aware-trade-aggregation.md).

## Watchlist model

`candela-domain::watchlist` stores an ordered, duplicate-free sequence of stable `InstrumentId` values. `WatchlistId` is opaque and supplied by the application/persistence boundary; `WatchlistName` is validated and preserved without normalization. Add, remove, move, rename, and exact-permutation reorder operations preserve the model invariants. The domain does not own symbol resolution, persistence, folders, synchronization, or UI behavior. See [ADR-0006](../decisions/0006-watchlist-domain-model.md).

## Error handling and observability

The executable composition root owns the global `tracing-subscriber` setup and uses `anyhow` for startup/workflow error context. Reusable domain APIs retain concrete error types (typically derived with `thiserror`). Libraries must never install a global subscriber. See [ADR-0003](../decisions/0003-error-handling-and-observability.md).

## Durable market-trade persistence

`candela-storage` owns SQLite infrastructure and exposes `SqliteMarketTradeProjection`. It stores normalized lifecycle events in an append-only, instrument-scoped journal, preserving exact decimal values and full-width timestamps/sequences as decimal text. Startup recovery batch-replays the ordered event history into a caller-configured `MarketTradeProjection`, then materializes OHLCV bars once; derived bars are not persisted. For each live event, domain projection is staged first, SQLite commits the journal event with WAL and `synchronous=FULL`, and only then is the in-memory candidate published. This preserves the ledger/projection consistency boundary across process crashes. The storage adapter acquires an OS-level advisory lock per instrument/database, preventing multiple live coordinators from publishing stale in-memory projections. See [persistence architecture](persistence.md) and [ADR-0022](../decisions/0022-durable-trade-event-journal-and-recovery.md).

## Current status

This is an evolving workspace foundation, not a complete market-analysis workstation or functional trading terminal. The native GPUI shell and initial chart panel are implemented; the panel currently renders deterministic synthetic OHLC data through the independent `candela-chart` library. Instrument-metadata discovery contracts and provider normalizers are implemented in `candela-ingestion`, and Bybit V5 Inverse REST transport is isolated in `candela-provider-bybit`. The embedded canonical reference manifest is populated, but Bybit discovery is not configured at application startup and no live feed is connected. `candela-storage` durably journals trade lifecycle events, atomically records provider-message inbox keys, and maintains a per-instrument fallback sequence high-water mark; recovery rebuilds the configured OHLCV projection. Provider trade-event transport, normalization, canonical event coordination, and application/chart integration remain unimplemented. Other application persistence domains are also deferred.

## Trade identity and lifecycle events

`MarketTradeId` is the canonical identity of one logical execution within an instrument-scoped lifecycle ledger. It is separate from `TradeSequence`, which remains only the tie-breaker in the `(timestamp, sequence)` ordering key. Optional `TradeSourceIdentity` retains an external trade ID together with its provider/feed namespace; external IDs are not assumed globally unique. `TradeRevision` is a non-zero monotonic version, and `MarketTradeEvent` explicitly distinguishes `New`, complete-payload `Corrected`, and `Cancelled` events. ID allocation, provider mapping, and event normalization remain ingestion-adapter responsibilities. The events are applied by `MarketTradeLedger`, described below. See [ADR-0019](../decisions/0019-stable-trade-identity-and-lifecycle-events.md).

## Transactional trade lifecycle ledger

`MarketTradeLedger` is an instrument-scoped, synchronous in-memory owner of canonical trade lifecycle state and its derived active `MarketTradeSeries`. It retains each identity's latest revision and exact event, optional immutable provider/feed-scoped source identity, and active observation or cancellation tombstone. Exact latest-event replay is idempotent; stale revisions, conflicting revision content, unknown identities, source identity reuse/change, correction after cancellation, and duplicate active `(timestamp, sequence)` keys are rejected. Corrections replace the complete observation and may move its order key. Each accepted event is staged against cloned identity/source/order indexes, the indexed order key is validated, and the active series is materialized before commit. A failed event leaves the ledger unchanged. The batch `replay` API validates every event in order and materializes the active series once after the batch succeeds. The update result exposes previous and current observations so downstream consumers can identify affected order keys. A single accepted event currently costs O(n) for staged index copies and series materialization; batch replay costs O(n log n) for n index updates and builds the series once. This is a correctness-first baseline, not a measured high-throughput implementation. The ledger is not persistent, does not deduplicate provider event IDs, and does not recompute OHLCV bars. Callers serialize access to each instance. The append-only streaming aggregator remains unchanged. See [ADR-0019](../decisions/0019-stable-trade-identity-and-lifecycle-events.md) and [ADR-0020](../decisions/0020-transactional-market-trade-ledger.md).

## Provider-neutral market-data ingestion

`candela-ingestion` currently implements the provider-neutral market-instrument discovery contract and houses deterministic provider-specific metadata normalizers and canonical discovery adapters. These adapters resolve exact provider references through explicit asset bindings and pre-registered canonical instrument identities; they do not perform network I/O. The focused `candela-provider-bybit` crate owns the first concrete REST transport, Bybit V5 Inverse instruments-info, while `candela-app` composes the transport, bounded worker, mapping, and catalog owner. This instrument-metadata pipeline is distinct from provider trade-event ingestion.

Provider trade-event ingestion remains future work: raw execution transport, deterministic execution normalization, canonical identity/revision/order coordination, and application integration are not yet present. External execution identity, provider message identity, canonical `MarketTradeId`, lifecycle `TradeRevision`, provider ordering sequence, and domain `TradeSequence` remain distinct contracts. Storage already persists provider-message inbox keys atomically with canonical journal events and maintains the per-instrument fallback sequence high-water mark in the same event transaction; schema v3 migration and recovery validate that state against the journal. These are storage-level guarantees, not an end-to-end exactly-once claim: provider adapters, stable identity semantics, provider ordering guarantees, and downstream delivery still need explicit implementation. See [ADR-0023](../decisions/0023-provider-neutral-market-data-ingestion.md) and [ADR-0024](../decisions/0024-durable-trade-sequence-allocation.md).
