# ADR-0005: Timeframe semantics for fixed and calendar intervals

- Status: Accepted
- Date: 2026-12-08

## Context

Candela needs a shared representation for time-based chart intervals. Intraday intervals such as seconds, minutes, and hours represent elapsed durations. Daily, weekly, monthly, quarterly, and yearly intervals represent calendar periods whose lengths and boundaries depend on calendars, timezones, daylight-saving transitions, and market sessions.

Representing every interval as a number of seconds would incorrectly equate calendar periods with fixed durations. A month is not a fixed number of seconds, and a daily market bar may represent a trading session rather than a rolling 24-hour window. The interval value must not silently choose an exchange calendar, timezone, or session policy.

Candela's `candela-chart` library already distinguishes UTC instants from date-only chart coordinates and uses Jiff internally for date/time validation and timezone operations. The application domain should express interval intent without depending on chart implementation types or leaking third-party date/time types into its public API.

## Decision

- Add `candela_domain::timeframe` with a `Timeframe` enum that distinguishes `Fixed` from `Calendar` intervals.
- Represent fixed intervals with `std::time::Duration`, preserving subsecond precision and rejecting zero durations.
- Represent calendar intervals as a non-zero `u32` multiplier plus a `CalendarUnit` (`Day`, `Week`, `Month`, `Quarter`, or `Year`). Reject a zero multiplier.
- Keep calendar alignment, timezone, daylight-saving behavior, exchange sessions, holidays, and week-start rules outside the interval value. A dedicated calendar/session policy will resolve those boundaries when market-data aggregation is designed.
- Do not expose a total ordering between `Timeframe` or `CalendarInterval` values. Comparing a calendar interval with a fixed duration requires a concrete calendar, timezone, and session context. `FixedInterval` remains orderable because elapsed durations have a well-defined ordering.
- Keep tick-, volume-, range-, and price-based bar construction outside `Timeframe`; those are event/price aggregation modes rather than time intervals.
- Do not add Jiff or another date/time dependency to `candela-domain` for this value model. Use a specialized date/time library in the later calendar/session adapter when actual calendar arithmetic and timezone resolution are required.
- Do not introduce provider-specific timeframe strings, parsing, serialization, or display labels until an external boundary requires a concrete mapping.

## Consequences

- Fixed and calendar intervals cannot be confused or compared as elapsed durations.
- Calendar multipliers preserve their semantic unit; one month is not converted to 30 days and one year is not converted to 365 days.
- The domain API remains small, deterministic, and independent of GPUI, data providers, storage, and `candela-chart` implementation details.
- Market-data and chart adapters must supply the relevant calendar/session policy when resolving calendar intervals into actual bar boundaries.
- Non-time-based chart types will require a separate model rather than overloading `Timeframe`.

## Validation

The domain integration tests cover positive/zero interval validation, subsecond precision, calendar multiplier preservation, distinct calendar units, and separation between fixed and calendar domains.
