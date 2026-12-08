# ADR-0011: Lazy session iteration within trading periods

- Status: Accepted
- Date: 2026-12-08

## Context

`TradingPeriod` provides deterministic half-open local-date boundaries and a lazy iterator over those dates. `MarketCalendar::resolve_on` resolves the effective sessions for one local date, applying weekly recurrence, date-specific closures, replacement schedules, timezone rules, and DST disambiguation.

Consumers need to traverse all effective sessions belonging to a calendar timeframe without eagerly collecting every date or every session in the period. This is important for large periods and for future aggregation pipelines that may stop early, stream data, or process bounded chunks.

## Decision

- Add `MarketCalendar::sessions_in(TradingPeriod)`, returning a public `MarketSessionIter`.
- Define membership by the session's local start date: only sessions whose start dates lie in the period's half-open date range are yielded. An overnight session started before the period is not included merely because it overlaps the first date.
- Resolve dates on demand using `TradingPeriod::dates` and the existing `resolve_on` contract.
- Buffer at most the resolved sessions for one local date. Do not materialize all dates or all period sessions.
- Yield `Result<ResolvedSession, MarketCalendarResolutionError>` so DST and calendar-resolution failures remain explicit.
- After yielding a resolution error, terminate the iterator and keep it fused; silently skipping an invalid date could produce incomplete market data.
- Preserve UTC start ordering within each date through `resolve_on`. The iterator visits local dates in ascending order. Cross-date UTC ordering is therefore deterministic under the calendar's existing timezone/session invariants.
- Do not add dependencies or couple the domain layer to chart aggregation, market-data providers, or storage.

## Consequences

- Callers can consume sessions incrementally and stop without resolving the rest of a period.
- Memory use is bounded by the sessions returned for one date, plus the iterator state.
- Date-specific closures naturally contribute no sessions; replacement schedules are resolved through the same path as ordinary dates.
- A session belongs to the period containing its local start date, not every period its elapsed interval overlaps. This avoids duplicating overnight sessions across adjacent timeframe buckets.
- The iterator reports the first resolution error and then stops. Recovery or partial-result policies belong to a higher-level aggregation boundary.
- This API does not fetch market data, create OHLC bars, or decide how bars spanning multiple sessions should be aggregated.

## Validation

Integration tests cover lazy traversal across a monthly period, date-specific closures and replacement schedules, exclusive start-date membership for overnight sessions, propagation of DST resolution errors, and fused behavior after failure.
