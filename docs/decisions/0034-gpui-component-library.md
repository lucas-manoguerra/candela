# ADR-0034: Adopt GPUI Component for the native application UI

- Status: accepted
- Date: 2026-12-13
- Decision owners: Candela maintainers

## Context

Candela now has a native GPUI 0.3.0 desktop shell, but its initial view is only a composition skeleton. Building common controls, theme infrastructure, focus behavior, overlays, resizable regions, and docking independently would duplicate mature work and expand the application's maintenance surface.

The UI layer must remain native Rust/GPUI. It must not introduce a WebView, browser runtime, or JavaScript dependency into the shipped application.

## Decision

Adopt `gpui-component` 0.13.0 as the initial presentation and interaction library.

- Pin the crate exactly to `=0.13.0`.
- Disable its default feature set and explicitly enable only `gpui-pre`, keeping the upstream GPUI backend selected.
- Keep Candela's direct `gpui` and `gpui_platform` dependencies and explicit platform backend configuration.
- Initialize the library once at application startup with `gpui_component::init`.
- Mount the application view beneath `gpui_component::Root` so its window-level focus, overlay, dialog, tooltip, menu, and notification facilities are available.
- Prefer its existing controls, resizable layouts, virtualized lists, tables, theme system, and docking implementation over application-owned reimplementations.
- Keep application state, domain rules, market data, and persistence in Candela-owned crates. The component library is a presentation/infrastructure dependency, not the owner of product state.
- Do not add `gpui-shell` or any JavaScript extension runtime.

The upstream package is Apache-2.0 licensed and its published 0.13.0 workspace pins the official GPUI runtime to 0.3.0. This preserves a single GPUI type identity with Candela's existing runtime.

## Chart boundary

The library's generic plotting components are not automatically selected as the market chart engine. Candela's OHLCV domain types and the independently versioned `candela-chart` boundary remain separate. Any chart renderer must be evaluated against exact decimal values, high-frequency updates, large history windows, interaction latency, and native rendering requirements before adoption.

## Consequences

- Candela can reuse a maintained component catalog and dock implementation rather than recreating common UI behavior.
- The application gains a required root wrapper and explicit component initialization.
- The dependency graph grows; feature selection stays explicit to avoid enabling unrelated optional integrations.
- Visual language and composition remain application decisions, and the library can be replaced behind application-owned adapters if future evidence warrants it.

## Validation

- Compile the production application and workspace on Ubuntu 24.04, Windows 2025, and macOS 26 Intel.
- Run formatting, Clippy, tests, documentation, and dependency/license audit in CI.
- Runtime visual validation of native overlays and docking remains a separate acceptance requirement; compile success alone does not establish visual correctness.

## References

- [GPUI Component 0.13.0 API](https://docs.rs/gpui-component/0.13.0/gpui_component/)
- [GPUI Kit upstream repository](https://github.com/longbridge/gpui-kit)
- [Upstream component manifest](https://github.com/longbridge/gpui-kit/blob/main/crates/component/Cargo.toml)
- [GPUI 0.3.0](https://docs.rs/gpui/0.3.0/gpui/)
