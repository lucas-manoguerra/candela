# ADR-0017: Session-aware trade-to-OHLCV aggregation

- Status: Accepted
- Date: 2026-12-08

## Context

Candela now has exact-decimal raw trade observations, ordered by `(timestamp, sequence)`, a market calendar that resolves UTC instants to sessions (including overnight ownership), and timeframe-specific bar series. The missing capability is a deterministic transformation from trade observations into OHLCV bars without coupling aggregation to storage, providers, or chart rendering.

Fixed elapsed intervals and calendar intervals have different alignment semantics. Fixed intervals must not be anchored to the Unix epoch because market sessions can begin at arbitrary local times and may be separated by breaks. Calendar intervals must use the market calendar's existing civil-date alignment and the resolved session's start-date label, not the trade's local civil date; otherwise post-midnight trades in overnight sessions can be grouped incorrectly.

## Decision

- Add a stateless `MarketTradeAggregator` bound to a borrowed `MarketCalendar`. It consumes a `MarketTradeSeries` and a `Timeframe`, and returns a new `MarketBarSeries` for the same instrument.
- Keep aggregation in `candela-domain`. The aggregator does not mutate source trades or calendar state, access providers, perform persistence, or depend on chart/UI crates.
- Resolve every trade through `MarketCalendar::session_containing`. The session interval is half-open (`[start, end)`). A trade without a containing session is rejected by default. An explicit `OutOfSessionTradePolicy::Ignore` is available only when the caller intentionally chooses to exclude such observations; ignored trades are never the implicit default.
- For fixed intervals, compute the bucket as `session_start + floor((trade_timestamp - session_start) / interval) * interval`. Each resolved session is an independent alignment segment. The last bucket is truncated at the session end for aggregation purposes; no empty bars are synthesized.
- For calendar intervals, use `MarketCalendar::period_containing(interval, session.trading_date())` and label the bar with the period's `start_date`. All sessions whose start dates fall in the same aligned period contribute to the same bar, including sessions spanning midnight.
- Determine open and close from the input series order `(timestamp, sequence)`. Determine high and low by exact `Price` comparisons. Sum `Volume` with checked decimal addition; overflow is an explicit aggregation error and never wraps or rounds.
- Emit bars only for buckets containing at least one accepted trade. Do not fill gaps, split by provider conditions, infer exchange-specific trading-date labels, or apply trade correction/cancellation protocols.
- Keep the aggregator deterministic and batch-oriented. Incremental streaming aggregation, revisions, watermarks, late-trade policies, and persistence are separate future contracts.
- Do not add dependencies.

## Consequences

- Fixed buckets are stable relative to actual resolved session starts and reset after each session break.
- Calendar buckets use existing epoch-anchored civil periods (day, ISO week, month, quarter, year) without converting them to elapsed durations.
- Equal-timestamp trades have deterministic open/close values because their sequence is already part of the series ordering.
- Exact decimal arithmetic is preserved through OHLCV construction; only checked volume addition is required.
- Out-of-session data cannot disappear silently: callers must accept the default error or explicitly choose ignore behavior.
- A session's final partial fixed bucket is represented by its bucket-start coordinate; the series timeframe remains the nominal interval.
- No zero-volume bars are synthesized for missing observations, and no provider-specific trading-date conventions are implied by `ResolvedSession::trading_date`.

## Validation

Integration tests cover fixed-session anchoring, session-break alignment resets, partial final buckets, calendar period grouping, overnight trading-date attribution, equal-timestamp sequence ordering, exact decimal values, volume overflow, default out-of-session rejection, explicit ignore behavior, and empty input. Workspace CI validates formatting, linting, compilation, tests, and documentation.
