# ADR-0009: Date-specific market calendar overrides

- Status: Accepted
- Date: 2026-12-08

## Context

Weekly session templates cannot describe exchange holidays, exceptional closures, delayed openings, early closes, or a one-off split schedule. These rules must not be encoded as changes to weekly recurrence because they apply to one concrete local date and may be sourced or versioned independently in future integrations.

The domain needs a small provider-independent primitive that composes with `MarketCalendar` while preserving its single-timezone and DST-resolution guarantees.

## Decision

- Add `TradingDate` as a validated Gregorian date value. Jiff remains an implementation detail; no Jiff type is exposed publicly.
- Add `OverrideSession` as a one-off local wall-clock interval. Its timezone is inherited from the containing `MarketCalendar`, and its DST gap/fold behavior is explicit.
- Add `MarketDateOverride::closed` for a full-day closure and `MarketDateOverride::replace_sessions` for a complete replacement schedule. Empty replacement lists are rejected; callers must use `closed` to express a closure.
- Add `MarketCalendar::with_date_overrides`. Overrides are sorted by date, duplicate dates are rejected, and a date-specific replacement takes precedence over weekly sessions whose local start date is that date.
- A date override does not truncate or cancel an overnight session that started on the preceding date. Such an interval may continue into a date marked closed. Callers that need to terminate the prior session must represent that rule explicitly in the prior date's schedule in a future extension.
- Replacement sessions are validated for local-time overlap at construction. Cross-date and DST-induced overlap is validated when resolving a concrete date, together with relevant adjacent sessions.
- Keep holiday datasets, exchange identifiers, data-source provenance/versioning, recurring holiday rules, and persistence outside this domain primitive. No external data provider or new dependency is introduced.

## Consequences

- Holidays and exceptional dates can be represented without mutating the recurring weekly schedule.
- Delayed opens, early closes, and special split sessions use the same explicit local-time and DST semantics as recurring sessions.
- The calendar's timezone remains a single source of truth; one-off sessions cannot silently introduce another timezone.
- Override lookup is deterministic and uses date-sorted storage. Resolution remains bounded to the requested date and relevant adjacent dates.
- The current API models replacement schedules, not partial modifications to individual weekly segments. A date override replaces all sessions starting on that local date.
- A closure suppresses sessions starting on the closed date but does not imply that all UTC instants falling on that date are closed when a prior overnight session remains active.

## Validation

Integration tests cover Gregorian validation and leap days, invalid session boundaries, empty and overlapping replacements, full-day closure, replacement schedules, duplicate override dates, preservation of prior-date overnight sessions, and overlap detection between an overnight override and following-date recurring sessions.
