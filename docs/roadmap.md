# Initial roadmap

This roadmap is directional. Work will be split into small issues and pull requests with explicit acceptance criteria.

1. **Foundation and product scope:** confirm licensing, define product boundaries, and maintain a capability inventory for the trading terminal and charting experience.
2. **Desktop framework integration:** currently gated. Adopt the official GPUI dependency path only after its standalone repository contains a consumable Cargo workspace and a coordinated release. A pinned Zed-revision proof of concept requires a separate approval and must pass measured repository/build-cost, Windows/Linux, and input/trackpad validation gates.
3. **Desktop shell:** after framework selection, establish application lifecycle, window composition, docking/layout contracts, input routing, and theme foundations.
4. **Core application model:** in progress. The initial instrument identity and listing types are implemented in `candela-domain`. Next, design timeframes/calendar semantics, watchlists, chart layouts, preferences, and workspace state as separate cohesive increments.
5. **Chart integration:** consume the independently versioned `candela-chart` library through a narrow application-owned adapter; keep chart-domain code independent of GPUI.
6. **Market data:** provider interfaces, streaming lifecycle, normalization, historical loading, and resilient error handling.
7. **Trading workflows:** introduce account, order, and execution capabilities only with explicit safety, correctness, and audit requirements.
8. **Hardening:** profiling, accessibility, platform validation, observability, security review, and release automation.

This roadmap does not imply that any listed capability is implemented. Each milestone requires design, tests, and documentation before release.
