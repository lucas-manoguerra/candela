# Initial roadmap

This roadmap is directional. Work will be split into small issues and pull requests with explicit acceptance criteria.

1. **Foundation and product scope:** confirm licensing, define product boundaries, and maintain a capability inventory for the trading terminal and charting experience.
2. **Desktop framework integration:** GPUI is selected. Validate the official published `gpui = 0.2.2` package in an isolated Windows/Linux proof-of-concept before adding it to the production workspace. If the package is insufficient, evaluate an exact pinned Zed revision with measured fetch/build cost. See [ADR-0002](decisions/0002-gpui-dependency-policy.md) and the [GPUI evaluation](research/gpui-evaluation.md).
3. **Desktop shell:** after the dependency proof passes, establish application lifecycle, window composition, docking/layout contracts, input routing, and theme foundations.
4. **Core application model:** in progress. `candela-domain` includes instrument identity, timeframes, ordered watchlists, timezone-aware session templates, and weekly market-calendar composition. Date-specific closures and replacement schedules are modeled through `MarketDateOverride`. `MarketCalendar::period_containing` now aligns calendar intervals to stable local civil-date ranges; periods now expose lazy date iteration and `MarketCalendar::sessions_in` lazily resolves their effective sessions. The next increment is a separate aggregation contract for market-data ranges and OHLC bar construction. Sourced exchange-holiday datasets with explicit provenance remain a separate evaluation. See [ADR-0007](decisions/0007-timezone-aware-trading-sessions.md), [ADR-0008](decisions/0008-weekly-market-calendar-composition.md), [ADR-0009](decisions/0009-date-specific-market-calendar-overrides.md), [ADR-0010](decisions/0010-calendar-timeframe-period-alignment.md), and [ADR-0011](decisions/0011-lazy-market-session-period-iteration.md).
5. **Chart integration:** consume the independently versioned `candela-chart` library through a narrow application-owned adapter; keep chart-domain code independent of GPUI.
6. **Market data:** provider interfaces, streaming lifecycle, normalization, historical loading, and resilient error handling.
7. **Trading workflows:** introduce account, order, and execution capabilities only with explicit safety, correctness, and audit requirements.
8. **Hardening:** profiling, accessibility, platform validation, observability, security review, and release automation.

This roadmap does not imply that any listed capability is implemented. Each milestone requires design, tests, and documentation before release.
