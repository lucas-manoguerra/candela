# ADR-0016: Market-calendar session lookup

- Status: Accepted
- Date: 2026-12-08

## Context

Trade aggregation needs to identify the effective market session for an absolute UTC execution timestamp. Looking only at the timestamp's local civil date is incorrect for overnight sessions: a trade after midnight can still belong to the session that started on the preceding date. The resolved session must also retain its original start-date label so downstream calendar aggregation can group observations consistently.

## Decision

Add `MarketCalendar::session_containing(MarketTimestamp)`, returning `Result<Option<ResolvedSession>, MarketCalendarResolutionError>`. Convert the instant to the calendar's IANA timezone, resolve sessions starting on that local date and only overnight sessions starting on the preceding local date, then select the interval containing the instant.

Session membership is the half-open UTC interval `[start, end)`: start is included and end is excluded. `None` means no configured session contains the timestamp; resolution failures remain explicit errors. `ResolvedSession` exposes `trading_date`, defined as the local civil date on which that session starts. This is not an exchange-specific trading-date convention and does not model labels such as a Sunday evening session assigned to Monday.

## Consequences

- Overnight sessions correctly own post-midnight trades without relabeling them to the next civil date.
- Date-specific overrides continue to govern sessions by their local start date; a closure does not truncate an overnight session that began the previous date.
- The lookup resolves at most two local start dates and reuses the existing calendar resolution and DST-overlap checks.
- Out-of-session trade policy remains the responsibility of the future aggregation layer; this API reports `None` rather than silently dropping data.
- No dependency or provider-specific behavior is introduced.

## Validation

Integration tests cover overnight ownership and trading-date preservation, inclusive/exclusive boundaries, out-of-session timestamps, and conversion through a non-UTC calendar timezone.
