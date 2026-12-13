# ADR-0007: Timezone-aware recurring trading sessions

- Status: Accepted
- Date: 2026-12-08

## Context

The timeframe model distinguishes elapsed intervals from calendar intervals, but it cannot resolve a daily or weekly market bar without knowing the relevant local trading schedule. Market sessions are defined by local wall-clock times in a geographic timezone, not by a fixed UTC offset or a fixed elapsed duration. Overnight sessions and daylight-saving transitions make a naive time-of-day comparison insufficient.

The domain needs a reusable session contract before exchange-specific holidays, early closes, and special trading dates are introduced. The contract must keep local civil time distinct from UTC instants, reject invalid schedules, and make ambiguous/nonexistent local boundaries an explicit policy choice. It must not expose a third-party datetime type in its public API.

## Decision

- Add `candela_domain::market_calendar` as a module in the existing domain crate. A separate crate is not justified until calendar data sources, exchange rules, or independent release needs establish a stronger boundary.
- Add validated `TimeZoneId` values backed by the IANA Time Zone Database, and retain the supplied identifier rather than attempting alias canonicalization.
- Represent session wall-clock boundaries with a small `LocalTime` value at one-second precision. A local time has no date, offset, or implied UTC instant.
- Represent active weekdays with a non-empty, duplicate-free bit set. The selected weekday identifies the local date on which the session starts.
- Define `SessionTemplate` with an explicit same-day or next-day end. Same-day sessions must end later than they start; next-day sessions may end earlier or at the same time, allowing overnight and full-day sessions while rejecting durations longer than 24 local clock hours.
- Resolve a template only for a concrete Gregorian start date. An inactive weekday returns no session. A resolved interval exposes signed Unix nanoseconds through Candela-owned types, not Jiff types.
- Require an explicit `DstDisambiguation` policy (`Reject`, `Earlier`, `Later`, or `Compatible`) for both session boundaries. Do not silently accept Jiff's default ambiguity behavior.
- Use Jiff behind the module boundary for IANA timezone lookup, Gregorian date validation, and DST-aware local-to-instant conversion. Declare Jiff `1.1.0` as the workspace dependency floor (with the workspace lockfile recording the resolved version) and retain the workspace MSRV of Rust `1.85`.
- Configure only the timezone database features needed by the supported desktop targets: system zoneinfo where available and the platform bundle where a canonical system database is unavailable. Do not enable system-local-time discovery because the domain requires explicit market timezones.
- Keep holidays, early closes, exceptional sessions, split sessions, exchange-specific rule sets, and calendar versioning outside this initial contract. They will be designed as separate increments rather than hidden in the weekly recurrence primitive.

## Dependency evaluation

Jiff `1.1.0` is dual-licensed MIT/Unlicense and declares Rust `1.85` as its MSRV, matching the workspace. It distinguishes civil date/time values from absolute timestamps, supports IANA timezone data, and exposes explicit resolution strategies for gaps and folds. This is particularly important because a local boundary can be nonexistent during a forward transition or occur twice during a backward transition.

Chrono is a mature alternative with a lower MSRV and an established ecosystem. However, IANA support requires an additional timezone provider such as `chrono-tz`, and the reviewed comparison documents less expressive handling of nonexistent local times. The `time` crate is another sound option, but IANA timezone integration relies on an additional crate and does not provide the same built-in timezone-database integration. Jiff best matches the immediate need while keeping the dependency private to the implementation.

Jiff's default feature set is broader than this module needs. The workspace disables default features and enables only `std`, `tzdb-zoneinfo`, `tzdb-bundle-platform`, and `tz-fat`. This avoids system-local-time discovery and unrelated platform lookup features while retaining the required desktop timezone data and optimized timezone lookup behavior.

## Consequences

- Session definitions are timezone-aware without confusing local wall time, UTC offsets, and elapsed duration.
- Overnight and 24-hour sessions have explicit semantics.
- DST gaps and folds cannot be resolved accidentally by an undocumented default.
- Jiff can be replaced behind this module without changing the public domain types, provided a replacement preserves the required semantics.
- On Windows, the platform timezone database bundle increases binary size and can lag upstream IANA updates until the dependency is updated. On systems with a canonical zoneinfo database, Jiff can use the system copy.
- The initial API describes one weekly recurring session window. A market with multiple daily segments can compose multiple templates; calendar-level composition and exceptional dates remain future work.
- Resolved UTC values are exposed as signed Unix nanoseconds to preserve nanosecond precision and avoid coupling `candela-domain` to `candela-chart` or Jiff.

## Validation

Integration tests cover timezone validation, wall-clock bounds, weekday invariants, same-day and overnight ordering, full-day sessions, inactive dates, invalid Gregorian dates, regular-session resolution, DST gaps under reject/compatible policies, and DST folds under earlier/later policies. The workspace must also pass its Rust `1.85` compatibility checks, formatting, Clippy, tests, and rustdoc warnings.

## References

- [Jiff 1.1.0 API documentation](https://docs.rs/jiff/1.1.0/jiff/).
- [Jiff comparison with Chrono and time](https://docs.rs/jiff/1.1.0/jiff/_documentation/comparison/index.html).
- [Chrono API documentation](https://docs.rs/chrono/latest/chrono/).
- [time crate API documentation](https://docs.rs/time/latest/time/).
