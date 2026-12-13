# ADR-0013: Timestamped market bars and separate time domains

- Status: Accepted
- Date: 2026-12-08

## Context

Candela now has exact decimal `Ohlcv` values, but a bar also needs a horizontal coordinate. Intraday bars are anchored to absolute instants, while daily and higher calendar bars are commonly keyed by a local trading date. Treating a date-only value as midnight UTC or midnight in an implicit timezone would change its meaning and can shift chart alignment.

`candela-chart` already models these as separate `UtcTimestamp` and `CalendarDate` variants in its own `TimePoint` API. The domain model must express the same semantic distinction without depending on the chart crate or exposing Jiff types.

## Decision

- Add `MarketTimestamp`, a Jiff-backed wrapper around an absolute UTC instant with nanosecond precision. Expose signed Unix nanosecond construction/access and timezone-qualified text parsing; keep Jiff private.
- Add `BarTime` with two distinct variants: `UtcTimestamp(MarketTimestamp)` and `TradingDate(TradingDate)`.
- Reuse the validated `TradingDate` domain value. A date-only bar coordinate is a local trading date; it does not contain a timezone or imply a midnight instant. The containing series/calendar context supplies its market timezone.
- Add `BarTimeDomain` and `cmp_same_domain`; coordinates from different domains are intentionally not orderable.
- Add `MarketBar` as the composition of one `BarTime` and one validated `Ohlcv` value. Its time coordinate identifies the intraday bar start or the date-only trading-date label; it is never a close timestamp or end boundary.
- Keep instrument identity and timeframe at the future series level rather than duplicating them in every bar. Do not add ordering, aggregation, gap filling, or provider-specific fields to `MarketBar`.
- Keep the chart adapter in `candela-app`: it may map `MarketTimestamp` to the chart's UTC timestamp and `TradingDate` to the chart's calendar date. Neither domain nor chart depends on the other.
- Do not add dependencies; the existing Jiff dependency is sufficient.

## Consequences

- Intraday and date-keyed bars cannot be accidentally mixed or compared as if they shared one timeline.
- UTC timestamps preserve nanosecond precision and normalize offset-qualified input to UTC.
- Date-only bars retain their local trading-date meaning and are not shifted by timezone conversion.
- A future `MarketBarSeries` can enforce a single time domain, instrument identity, timeframe, ordering, and duplicate-time policy at collection boundaries.
- `MarketBar` remains a value object; resampling and OHLCV aggregation are separate policies that consume ordered observations and market sessions.

## Validation

Unit and integration tests cover nanosecond precision, pre-epoch timestamps, out-of-range rejection, offset normalization, same-domain ordering, cross-domain comparison rejection, and composition with OHLCV values.
