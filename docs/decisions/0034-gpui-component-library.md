# ADR-0034: Evaluate GPUI Kit against the official GPUI runtime

- Status: accepted
- Date: 2026-12-13
- Decision owners: Candela maintainers

## Context

Candela pins the official `gpui = "=0.3.0"` and `gpui_platform = "=0.3.0"` crates. Reusing a mature native component library remains preferable to independently recreating common controls, focus management, overlays, themes, virtualized collections, and docking.

Compatibility must be assessed against the exact source revision and feature set being consumed. The published GPUI Kit `v0.13.0` release and the repository's later `main` revision are not interchangeable artifacts.

## Evidence

### Published release: incompatible

The initial integration attempt used the published `gpui-component = "=0.13.0"` package. Candela CI rejected that combination on Ubuntu 24.04, Windows 2025, and macOS 26 Intel because the release's default `gpui-pre` feature selected the separately versioned `gpui-pre 0.3.16` runtime. Its `App`, `Window`, `Context`, `Render`, and `AnyView` types cannot be mixed with the official GPUI 0.3.0 types used by Candela.

The tagged `v0.13.0` workspace pins the `gpui-pre` runtime and platform family to `0.3.16`. The published package must therefore not be added to Candela while the application remains on official GPUI 0.3.0.

### Upstream main: promising, not yet consumer-validated

The upstream GPUI Kit `main` revision inspected for this decision is:

- Commit: `dc8c190254a760486632b5a8f819ae7d9e360c2d`
- Workspace pins: official `gpui = "=0.3.0"` and `gpui_platform = "=0.3.0"`.
- The component crate's `gpui-pre` feature selects that official GPUI dependency; the feature name is retained as a backend selector and does not itself mean the old `gpui-pre 0.3.16` runtime is linked.
- The workspace still uses `gpui-pre-macros = "=0.3.16"` for its macro layer. This is distinct from the runtime packages and must remain visible in dependency-graph and compile validation.
- The upstream CI run associated with this revision completed successfully across its configured checks and platform jobs.

This is an untagged upstream source revision, not the published crates.io artifact. Upstream CI does not prove that Candela's own dependency graph, feature unification, application startup, or platform configuration will compile and behave correctly.

## Decision

Do not integrate the published crates.io `gpui-component 0.13.0` release into Candela.

Treat the inspected GPUI Kit main revision as the preferred candidate for a separate, narrowly scoped consumer-integration pull request. That PR must pin the exact Git revision `dc8c190254a760486632b5a8f819ae7d9e360c2d`; it must not depend on a moving branch or assume that the crates.io `0.13.0` release contains the same source.

The consumer integration must:

- Preserve one official GPUI runtime at exactly `0.3.0`, including the platform crates.
- Inspect the resolved dependency graph to ensure no separate `gpui-pre 0.3.16` runtime is introduced.
- Select the smallest suitable GPUI Kit facade/component feature set; do not enable its JavaScript shell, WebView, or extension runtime.
- Compile the actual Candela application on Ubuntu 24.04, Windows 2025, and macOS 26 Intel.
- Exercise a minimal native component/root initialization and verify basic rendering, focus, keyboard input, and overlay behavior where supported by the test environment.
- Keep Candela's domain, market-data, chart, and persistence ownership independent of the UI library.

No production dependency is added by this documentation decision. Adoption remains conditional on the consumer integration passing its own CI and review.

## Consequences

- Candela retains the official GPUI 0.3.0 runtime and native shell until the candidate passes consumer validation.
- The published `gpui-component 0.13.0` artifact is explicitly excluded; the inspected upstream Git revision is a separate candidate.
- GPUI Kit's mature controls, virtualized lists/tables, themes, and docking can be evaluated incrementally instead of reimplemented prematurely.
- Runtime visual validation remains separate from compilation success.
- The chart engine remains an independent Candela boundary; GPUI Kit's generic charting components are not automatically selected as the OHLCV renderer.

## References

- [GPUI Kit repository](https://github.com/longbridge/gpui-kit)
- [Inspected upstream revision](https://github.com/longbridge/gpui-kit/tree/dc8c190254a760486632b5a8f819ae7d9e360c2d)
- [Published v0.13.0 component manifest](https://github.com/longbridge/gpui-kit/blob/v0.13.0/crates/component/Cargo.toml)
- [Inspected revision workspace dependency pins](https://github.com/longbridge/gpui-kit/blob/dc8c190254a760486632b5a8f819ae7d9e360c2d/Cargo.toml)
- [Official GPUI 0.3.0](https://docs.rs/gpui/0.3.0/gpui/)
