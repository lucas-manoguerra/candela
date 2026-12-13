# ADR-0010: Calendar timeframe period alignment

- Status: Accepted
- Date: 2026-12-08

## Context

`CalendarInterval` deliberately preserves calendar units instead of pretending that days, weeks, months, quarters, and years have fixed elapsed durations. The market calendar now provides local trading dates, recurring sessions, and date-specific replacements, but there is no explicit contract for aligning a calendar timeframe to a concrete civil-date range.

Chart aggregation needs deterministic period boundaries before it can collect the sessions and market data belonging to a daily, weekly, monthly, quarterly, or yearly bar. Alignment must be stable across requests, independent of the dates on which a market happens to be open, and performed in the market calendar's local date domain.

## Decision

- Add `TradingPeriod`, a half-open `[start_date, end_date_exclusive)` range of validated `TradingDate` values.
- Add `MarketCalendar::period_containing(CalendarInterval, TradingDate)` as the boundary-alignment operation.
- Expose `TradingPeriod::dates()` as a lazy, fused iterator over the half-open date range; do not allocate all dates eagerly.
- Anchor one-day intervals at 1970-01-01; multi-day intervals use consecutive groups from that anchor.
- Anchor week intervals to ISO Monday 1970-01-05; multi-week intervals use consecutive ISO-week groups from that anchor.
- Anchor month, quarter, and year intervals at January 1970; multipliers are counted in their respective calendar units.
- Use Jiff's civil-date arithmetic internally. Do not expose Jiff types or convert calendar periods to elapsed seconds.
- Keep period alignment independent of session availability and date overrides. Consumers enumerate dates in the returned half-open range and call `MarketCalendar::resolve_on` to obtain actual sessions. Closed dates therefore contribute no sessions without shifting period alignment.
- Return a typed error if either boundary falls outside the supported Gregorian date range.
- Do not add dependencies; existing Jiff support is sufficient.

## Consequences

- Every calendar interval maps a local trading date to one deterministic civil-date bucket.
- Weekly boundaries follow ISO Monday rather than locale-specific week conventions.
- Multi-unit periods have a stable epoch anchor and do not drift based on the first requested date.
- The API intentionally does not yet produce OHLC bars, enumerate all sessions in a period, or define exchange-specific weekly/monthly anchoring. Those responsibilities belong to a later aggregation layer with explicit data-range and session policies.
- DST affects resolved session instants, not civil-date period membership.

## Validation

Integration tests cover one- and multi-day alignment, dates before the epoch, ISO week boundaries, multi-week alignment, month ends and leap days, quarter boundaries, multi-year alignment, and invariance to session availability, lazy date iteration, and fused end-of-range behavior.
