# ADR-0008: Weekly market calendar composition

- Status: Accepted
- Date: 2026-12-08

## Context

The recurring `SessionTemplate` primitive defines one weekly local-time window. A market can have multiple distinct windows in a trading day (for example, a morning session and an afternoon session), and overnight windows can interact with sessions that begin on the following weekday. A market schedule therefore needs a composition boundary that guarantees one timezone and prevents conflicting recurring windows.

This increment must not silently grow into a global exchange-calendar implementation. Holiday rules, early closes, special dates, and external calendar data have different lifecycle and provenance requirements and should be designed separately.

## Decision

- Add `candela_domain::market_calendar::MarketCalendar` as a composition of one or more `SessionTemplate` values.
- Require all templates in a calendar to use the same validated IANA timezone. The timezone is obtained from the contained templates; it is not duplicated as separate mutable state.
- Reject an empty schedule and reject any recurring local-time overlap across the seven-day cycle. The overlap check includes overnight windows and the Sunday-to-Monday boundary. Adjacent windows are allowed.
- Preserve declaration order in `sessions()` so the domain does not impose a presentation order on user-authored configuration.
- Resolve a concrete local date by resolving its sessions plus only relevant adjacent overnight windows: previous-date templates that end on the requested date, and following-date templates when a requested-date session crosses midnight. Check the combined UTC timeline for DST-induced overlaps, then return only intervals whose local start date is the requested date, sorted by UTC start instant.
- Check the resolved UTC intervals again. Explicit DST gap/fold policies can move local boundaries, so a schedule that is non-overlapping in wall-clock terms may still overlap on a particular transition date; report this as a resolution error rather than returning contradictory intervals.
- Keep the public API framework- and provider-independent. Do not add calendar IDs, exchange identifiers, names, persistence, or external market-calendar datasets at this stage.
- Keep holidays, early closes, exceptional dates, split-session overrides, and data-source versioning out of the weekly recurrence model. These are implemented as explicit calendar-date overrides; see [ADR-0009](0009-date-specific-market-calendar-overrides.md).

## Consequences

- Multiple intraday segments can be represented without merging them into a misleading continuous interval.
- The model prevents recurring overlaps, including overnight conflicts across weekdays and the weekly boundary.
- Callers receive deterministic UTC-ordered intervals for a local trading date while the configured declaration order remains available for editing or persistence.
- A DST policy that produces overlapping absolute intervals is surfaced as an error on the affected date. Resolution also reports unresolved boundaries on relevant adjacent overnight windows because those intervals are needed to validate continuity. Unrelated same-day sessions on adjacent dates do not affect the requested date.
- The constructor expands the active weekdays into local-time windows and validates them with an O(k log k) sort, where k is the number of generated weekday windows. Date resolution checks at most a three-day window because a session can last up to 24 local hours, and only resolves adjacent templates that can overlap the requested date. No external data or runtime cache is required.
- The calendar currently describes recurring session start dates, not a full exchange calendar. It does not claim that a date is an exchange business day when no session template starts on it.

## Validation

Integration tests cover empty calendars, timezone consistency, multiple non-overlapping segments, declaration-order preservation, same-day and overnight overlap, Sunday-to-Monday overlap, adjacent windows, UTC ordering, inactive dates, and DST-induced overlap after boundary disambiguation.
