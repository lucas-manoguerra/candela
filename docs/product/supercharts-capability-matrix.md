# Supercharts capability matrix

- Status: initial product-scope inventory; requirements are not yet fully decomposed.
- Product boundary: analysis-only; see [ADR-0031](../decisions/0031-analysis-only-product-scope.md).
- Audit date: 2026-12-07
- Primary behavioral reference: TradingView Supercharts public Help Center.
- Related implementation reference: `candela-chart` and its independently maintained Lightweight Charts v5.3.0 research baseline.

This matrix defines the observable product surface that Candela intends to evaluate. It is a requirements inventory, not a statement that Candela currently implements these capabilities. TradingView's product, charting library, data services, broker integrations, and subscription-dependent features are distinct systems; they must not be treated as interchangeable.

## Status vocabulary

| Status | Meaning |
| --- | --- |
| Not assessed | Scope is identified, but requirements and edge cases are not yet specified. |
| Specified | Observable acceptance criteria and ownership are documented. |
| In progress | Implementation is underway on a reviewed task branch. |
| Implemented | Code exists, but full acceptance evidence is incomplete. |
| Verified | Acceptance tests pass on supported platforms and representative data. |
| Deferred | Explicitly postponed with rationale and revisit conditions. |

No capability below is currently claimed as implemented or verified.

## Capability inventory

| ID | Area | Required capability | Primary owner | Current status | Minimum acceptance evidence |
| --- | --- | --- | --- | --- |
| SC-001 | Instruments | Search, resolve, identify, and switch symbols across supported asset classes and exchanges. | Application + data adapters | Not assessed | Deterministic symbol-resolution tests; unresolved and ambiguous symbols handled explicitly. |
| SC-002 | Market data | Historical OHLCV, streaming updates, session metadata, corrections, gaps, and provider failures. | Data adapters + chart core | Not assessed | Contract tests for ordering, duplicates, reconnects, stale data, and historical/live handoff. |
| SC-003 | Timeframes | Standard and custom time intervals, seconds/ticks where supported, and price-based interval configuration. | Data adapters + chart core | Not assessed | Interval parsing, aggregation, boundary, and timezone tests. |
| SC-004 | Chart types | Classic line/area/baseline, OHLC/bar, candlestick variants, Heikin Ashi, and high-low representations. | Chart core | Not assessed | Golden-image and data-transformation tests per chart type. |
| SC-005 | Derived chart types | Renko, Line Break, Kagi, Point & Figure, and Range charts with explicit calculation inputs. | Chart core | Not assessed | Deterministic construction tests, reversal cases, and documented synthetic-price semantics. |
| SC-006 | Volume analysis | Volume, volume delta, footprint, session volume profile, and time-price-opportunity visualizations. | Chart core + market data | Not assessed | Price-level aggregation tests and fixtures with known trade/volume distributions. |
| SC-007 | Comparison | Multiple symbols and series on one chart, with clear normalization and scale assignment. | Chart core + data adapters | Not assessed | Alignment tests for different sessions, currencies, missing points, and scale modes. |
| SC-008 | Scales | Time and price scales, multiple/overlay scales, autoscaling, inversion, margins, and coordinate conversion. | Chart core | Not assessed | Property tests for transforms, visible ranges, autoscale, and numerical edge cases. |
| SC-009 | Panes | Multiple panes, independent sizing, series movement, separators, and pane lifecycle. | Chart core | Not assessed | Layout invariants and lifecycle tests after adding, moving, and removing series. |
| SC-010 | Indicators | Built-in technical indicators, configurable inputs/styles, overlay and separate-pane placement. | Indicator engine + chart core | Not assessed | Reference-value tests, parameter validation, and rendering tests. |
| SC-011 | Fundamentals | Fundamental and market metrics where supported by licensed data providers. | Data adapters + application | Not assessed | Provider contract tests, unit/currency metadata, and explicit unavailable-data behavior. |
| SC-012 | Custom studies | A versioned extension contract for custom indicators and strategies; scripting language is a separate decision. | Indicator engine + application | Not assessed | Sandboxed execution design, deterministic fixtures, resource limits, and API compatibility tests. |
| SC-013 | Templates | Save, apply, rename, and delete indicator sets and their parameters. | Application + chart state | Not assessed | Round-trip serialization tests and migration coverage. |
| SC-014 | Drawings | Trend lines, rays, channels, pitchforks, Fibonacci/Gann tools, patterns, cycles, and geometric shapes. | Chart core | Not assessed | Geometry, anchoring, hit-testing, editing, and golden-image tests for each tool family. |
| SC-015 | Annotations | Text, notes, labels, callouts, tables, pins, icons, images, and comments where licensing permits. | Chart core + application | Not assessed | Persistence, selection, layout, clipping, and accessibility tests. |
| SC-016 | Drawing management | Object tree, selection, multi-select, z-order, lock, hide, delete, copy/paste, magnet, and favorites. | Chart core + application | Not assessed | Interaction-state tests and undo/redo invariants. |
| SC-017 | Measurement | Price/time range measurement, long/short position risk-reward tools, and volume-profile drawing tools. | Chart core | Not assessed | Formula tests, coordinate tests, and precision/rounding rules. |
| SC-018 | Navigation | Crosshair modes, pan, zoom, scroll, axis drag, keyboard shortcuts, touch/trackpad gestures, and quick search. | Chart core + desktop UI | Not assessed | Input-state tests plus platform-specific interaction verification. |
| SC-019 | Alerts | Price, indicator, strategy, drawing, and pattern conditions with expiry and notification routing. | Application + alert service | Not assessed | Deterministic trigger tests, duplicate suppression, lifecycle and delivery-failure tests. |
| SC-020 | Replay | Historical bar replay, stepping, playback speed, seeking, and synchronized multi-chart replay. | Data adapters + chart core + application | Deferred (out of scope) | Must remain absent from the initial product; reconsider only through an explicit product decision. |
| SC-021 | Layouts | Single/multi-chart layouts, per-chart settings, chart maximize/switch, and configurable arrangement. | Application + chart core | Not assessed | Save/restore round trips and layout constraint tests. |
| SC-022 | Synchronization | Optional sync of symbol, interval, crosshair, visible range, and drawings within/global across layouts. | Application + chart core | Not assessed | Explicit sync-scope tests; disabled synchronization must not leak state. |
| SC-023 | Persistence | Manual save, autosave, crash-safe recovery, versioned state, and migration. | Application | Not assessed | Atomic-write, corruption recovery, migration, and multi-window conflict tests. |
| SC-024 | Export/share | Chart image, visible data export, layout duplication, and shareable read-only state where supported. | Application + chart core | Not assessed | Export fidelity, data correctness, and permission tests. |
| SC-025 | Watchlists | Create/import/edit lists, navigate symbols, and display instrument details. | Application + data adapters | Not assessed | Persistence, import validation, and symbol navigation tests. |
| SC-026 | News/events | Relevant news, economic/company events, and session/market status overlays. | Data adapters + application | Not assessed | Timestamp/source attribution, deduplication, and stale-data behavior. |
| SC-027 | Screeners | Filter and rank instruments using supported market/fundamental fields. | Data adapters + application | Not assessed | Query correctness, pagination, and provider-limit tests. |
| SC-028 | Trading | Broker connections, order entry/edit/cancel, positions, executions, and chart-linked order markers. | Broker adapters + application | Deferred (out of scope) | No broker/order/execution interfaces or trading domain in the initial product. |
| SC-029 | Paper trading | Simulated accounts, order fills, positions, P&L, and replay-safe behavior. | Trading domain + application | Deferred (out of scope) | No simulated accounts, matching engine, or paper-trading UI in the initial product. |
| SC-030 | DOM/price ladder | Read-only depth-of-market visualization where feed data exists. Price-ladder order interactions are excluded. | Data adapters + chart/UI | Not assessed | Depth aggregation and rendering tests; no order submission or broker interaction. |
| SC-031 | Accessibility | Keyboard operation, focus semantics, readable chart descriptions, contrast, and scalable UI. | Desktop UI + chart core | Not assessed | Keyboard-only scenarios, accessibility inspection, and documented exceptions. |
| SC-032 | Reliability/performance | Large histories, high-frequency updates, bounded memory, responsive input, and leak-free lifecycle. | All owners | Not assessed | Reproducible benchmarks, profiling evidence, stress tests, and lifecycle checks. |

## Ownership boundaries

- **candela-chart:** chart-domain model, series, scales, panes, renderers, coordinate transforms, chart-local interactions, drawing geometry, and chart-state serialization contracts.
- **candela Desktop:** workspace/layout orchestration, symbol search UX, watchlists, alert management, settings, persistence, menus, accessibility integration, and application lifecycle.
- **Data adapters:** historical/realtime feeds, instrument metadata, sessions, fundamentals, news, and provider-specific normalization.
- **Trading/broker adapters:** excluded from the initial analysis-only product. No broker, account, order, execution, or position-management integration is planned.
- **External services:** capabilities that require third-party data, licensing, hosted computation, or broker agreements. These must have explicit provider and legal decisions.

The chart library must not acquire direct dependencies on broker APIs, network providers, user accounts, or desktop UI frameworks.

## Acceptance and traceability rules

1. Every capability promoted from **Not assessed** to **Specified** must have user-visible behavior, edge cases, ownership, dependencies, and acceptance tests.
2. A capability is not **Verified** because it compiles or renders a happy-path example. It requires deterministic correctness tests and interaction evidence where applicable.
3. Financial calculations must define units, precision, rounding, timezone/session semantics, missing data, and corporate-action treatment where relevant.
4. The initial product has no replay or trading state. Historical and live market-data paths must still be isolated to prevent stale or incomplete historical data from corrupting live chart updates.
5. Data-dependent features require a provider contract and licensing review before implementation is represented as available.
6. Supercharts parity must be tracked at the observable behavior level. Similar names or screenshots do not establish equivalent semantics.
7. Changes to this matrix must identify the affected capability IDs in their issue and pull request.

## Public reference material

- [Getting started with Supercharts](https://www.tradingview.com/support/solutions/43000746464-getting-started-with-supercharts/)
- [Chart types available on TradingView](https://www.tradingview.com/support/solutions/43000703407-chart-types-available-on-tradingview/)
- [Drawing tools available on TradingView](https://www.tradingview.com/support/solutions/43000703396-drawing-tools-available-on-tradingview/)
- [Layouts, charts, drawings, indicators, and their interaction](https://www.tradingview.com/support/solutions/43000692404-layouts-charts-drawings-indicators-and-their-interaction/)
- [Custom chart intervals](https://www.tradingview.com/support/solutions/43000543883-custom-chart-intervals-personalizing-your-analysis/)
- [Bar Replay](https://www.tradingview.com/support/solutions/43000712747-bar-replay-how-and-why-to-test-a-strategy-in-the-past/)
- [Technical alerts](https://www.tradingview.com/support/solutions/43000763315-getting-started-with-technical-alerts/)
- [candela-chart](https://github.com/lucas-manoguerra/candela-chart)

This inventory is based on public documentation available on the audit date. It is not exhaustive proof of every TradingView feature, and feature availability may vary by plan, market, data provider, and platform. Continue research before treating the inventory as a complete parity contract.
