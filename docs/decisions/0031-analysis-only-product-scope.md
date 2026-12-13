# ADR-0031: Analysis-only product scope

- Status: Accepted
- Date: 2026-12-13

## Context

Candela is initially intended to be a desktop platform for market observation and technical analysis. The user does not intend to place trades through the application at this stage. The product must not accumulate trading-execution, social-network, or account infrastructure that is not needed for chart analysis.

This scope applies to the initial product and its architecture. It does not prevent a separately reviewed future product decision, but excluded capabilities must not be introduced implicitly as part of market-data or chart work.

## Decision

Candela is an analysis-only market workstation.

### In scope

- Native desktop application for Windows, macOS, and Linux, built in Rust with GPUI.
- Instrument discovery, symbol search, instrument metadata, favorites, and watchlists.
- Historical and live market-data visualization through provider adapters.
- Candlestick, OHLC, line, area, and volume chart presentations as supported by the chart engine.
- Timeframe selection, chart navigation, zoom, pan, crosshair, and chart viewport management.
- Technical indicators and their configuration.
- Drawing and annotation tools for technical analysis.
- Multiple charts, panes, layouts, and locally persisted workspace preferences.
- Local-first workspace and chart state, available without an account or mandatory application server.

### Explicitly out of scope

- Order entry, order routing, execution, brokerage connections, and position/account management.
- Paper trading, simulated operations, and trading journals.
- Bar Replay, market replay, and playback/simulation of historical sessions.
- Community, chat, social feeds, publishing, and shared public profiles.
- Candela user registration, authentication, account identity, and cloud account synchronization.

### Architectural constraints

1. Market-data connectivity is read-only. Provider adapters expose market observations and reference data, not order-submission APIs.
2. No order, position, wallet, broker-account, or execution domain is introduced for the initial product.
3. No replay clock, playback controller, or historical-session simulation subsystem is introduced.
4. Chart annotations, layouts, watchlists, and preferences are local user workspace data.
5. Public data endpoints are preferred where available. Provider credentials, if needed for a data subscription, remain optional provider-scoped credentials and are not Candela accounts.
6. UI navigation and terminology must describe analysis workflows and must not imply that users can trade through Candela.

## Consequences

- The product can focus engineering effort on chart fidelity, data quality, indicator correctness, interaction performance, and local workspace reliability.
- Market-data ingestion remains necessary, but execution infrastructure is not.
- Existing generic domain primitives may be reused where they serve market-data analysis; trade lifecycle infrastructure must not be mistaken for a commitment to broker execution or trading features.
- Any future proposal to add an excluded capability requires an explicit product and architecture decision.

## Acceptance criteria

- The application opens directly into a local analysis workspace without registration or sign-in.
- Users can discover instruments, maintain watchlists, inspect historical/live charts, configure indicators, and annotate charts.
- Market-data provider failures do not prevent opening locally persisted workspaces.
- No order execution, paper trading, replay, community, or Candela account workflow is exposed.
- The application does not require a browser runtime, WebView, or JavaScript application layer.
