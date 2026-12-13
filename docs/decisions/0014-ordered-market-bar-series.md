# ADR-0014: Ordered market-bar series contract

- Status: Accepted
- Date: 2026-12-08

## Context

`MarketBar` combines a time coordinate and validated OHLCV values, but a trading instrument's history requires a collection contract. A series needs stable instrument identity, a timeframe, one consistent time domain, strict ordering, and explicit behavior for live updates and historical corrections.

`candela-chart::SeriesBuffer` already uses a contiguous vector, rejects mixed time domains, appends newer observations, replaces the latest observation at an equal coordinate, and supports explicit historical insertion/replacement. `candela-domain` needs an equivalent domain-owned contract without depending on chart observations or chart storage.

## Decision

- Add `MarketBarSeries`, containing one `InstrumentId`, one `Timeframe`, and a contiguous `Vec<MarketBar>`.
- Derive the required coordinate domain from timeframe semantics: `Timeframe::Fixed` requires `BarTime::UtcTimestamp`; `Timeframe::Calendar` requires `BarTime::TradingDate`.
- Require bars to have strictly increasing, unique coordinates. No automatic sorting or silent duplicate resolution is performed during complete dataset replacement.
- Add `replace_all`, validating the complete incoming vector before mutating the series. A failed replacement leaves the original series unchanged.
- Add `update_latest`: append a newer bar, replace the latest bar at an equal coordinate, and reject an older coordinate. This is the expected hot-path update for streaming bars.
- Add `update_historical`: use binary search to replace an existing coordinate or insert a missing historical bar while preserving order. Vector insertion is O(n) and is intended for corrections/backfills, not continuous out-of-order feed delivery.
- Keep instrument identity, timeframe, and time-domain metadata stable when clearing the series.
- Do not fill gaps, aggregate ticks, resample, or apply market-calendar rules in the series container. Those policies belong to a separate aggregation layer.
- Keep the domain collection independent of `candela-chart::SeriesBuffer`; the application adapter may translate a validated series to chart observations.

## Consequences

- A fixed-duration series cannot accidentally contain date-only bars, and a calendar series cannot accidentally contain UTC timestamp bars.
- Live latest-bar updates are amortized O(1) vector append or O(1) latest replacement.
- Newer historical updates append in O(1); historical corrections use O(log n) search plus O(n) insertion when a new coordinate is added.
- Bulk replacement is transactional with O(n) validation and preserves caller-provided order only when already strictly increasing.
- The series is a storage/validation boundary, not a bar-construction or market-data-provider abstraction.

## Validation

Unit and integration tests cover timeframe/domain mapping, append and latest replacement, rejection of older live updates, historical insertion/replacement, strict ordering, transactional bulk replacement, and preservation of series identity after clearing.
