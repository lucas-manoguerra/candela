# Initial roadmap

This roadmap is directional. Work will be split into small issues and pull requests with explicit acceptance criteria.

1. **Foundation:** workspace, architecture boundaries, CI, documentation, and licensing decision.
2. **Desktop shell:** validate and integrate the supported GPUI release and establish application lifecycle and window composition.
3. **Core application model:** define domain boundaries for instruments, watchlists, layouts, and user preferences.
4. **Chart integration:** consume the independently versioned `candela-chart` library through a narrow adapter.
5. **Market data:** provider interfaces, streaming lifecycle, normalization, and resilient error handling.
6. **Trading workflows:** introduce account, order, and execution capabilities only with explicit safety and correctness requirements.
7. **Hardening:** profiling, accessibility, platform validation, observability, security review, and release automation.

This roadmap does not imply that any listed capability is implemented. Each milestone requires design, tests, and documentation before release.
