# ADR-0002: GPUI dependency and integration policy

- Status: Accepted
- Date: 2026-12-07
- Reassessed: 2026-12-08

## Context

GPUI is the selected desktop UI framework for Candela. The official project website, [gpui.rs](https://gpui.rs/), identifies GPUI as a GPU-accelerated Rust UI framework from the creators of Zed and Delta. Its documentation links the implementation to the `gpui` crate in the `zed-industries/zed` repository; the site is not evidence of a separately released standalone source repository.

The official Zed source is available in the Zed monorepo. At the reassessment point, its `main` commit was `bfd215d8096f3d7fbcceb0e3e370b0781bc0bf85`. The source workspace contains the `gpui`, `gpui_platform`, and platform backend crates. The upstream `gpui` manifest still declares version `0.2.2`; `gpui_platform` declares `0.1.0`. Both use workspace dependencies and local path relationships.

The official `gpui` package is published on crates.io as `gpui = 0.2.2` (Apache-2.0; repository `zed-industries/zed`). Its published source includes platform implementations and `Application::new()`. However, a crates.io lookup for `gpui_platform` returns no package. This differs from the current upstream README's example, which imports `gpui_platform::application()`. The website's `Application::new()` example matches the published `gpui 0.2.2` API. Therefore, package availability and API examples must be assessed independently; do not assume both upstream crates are published or version-aligned.

The official standalone repository `zed-industries/gpui` remains a placeholder without a consumable Cargo workspace at this reassessment. The current source remains tied to Zed. GitHub reports the Zed repository at approximately 567,310 KB; this is repository metadata, not a measured clone or Cargo fetch size. A Git dependency would resolve source from the large monorepo and may introduce significant fetch/build coupling.

GPUI remains pre-1.0 and can introduce breaking API changes. The published `gpui 0.2.2` package is an official candidate, but it predates the current upstream source and has not yet passed Candela's Windows/Linux build and runtime validation. A local Cargo proof-of-concept could not complete dependency resolution in the current environment because the crates.io index/dependency download stalled; this is an environment limitation, not evidence that GPUI itself fails to build.

## Decision

1. GPUI remains the selected desktop framework; do not treat it as unavailable or replace it with another UI framework.
2. Do not add a GPUI dependency to the production workspace until an isolated proof-of-concept validates the exact official package/revision and platform behavior.
3. First validate the published official `gpui = "=0.2.2"` package by itself on Windows and Linux. Do not add `gpui_platform` from an unofficial fork or assume a crates.io package exists.
4. If the published package lacks required functionality, evaluate a Git dependency pinned to an exact Zed commit. Measure actual fetch/checkout size, clean and incremental build times, binary size, and transitive dependency impact before considering adoption.
5. Do not use a moving Git branch, wildcard dependency, or unofficial GPUI fork in production.
6. Keep domain types, application state, and `candela-chart` independent of GPUI. Once a dependency route passes validation, isolate framework-specific lifecycle, windows, input, and rendering behind application-side adapters.
7. Implement GPUI-specific event adapters only against the exact dependency revision that has compiled and been behaviorally tested.

## Adoption gates

The isolated proof-of-concept must:

- Build with a committed lockfile and an exact crate version or Git revision.
- Open and close a native window and render text on Windows and Linux.
- Verify event dispatch, focus, pointer capture/release, wheel delta semantics, cancellation, resize, and high-DPI scaling.
- Verify trackpad scrolling and pinch/zoom where hardware is available; record unavailable hardware tests explicitly.
- Record dependency graph size, clean/incremental build time, and resulting binary size.
- Audit the selected source license and transitive dependency licenses/notices.
- Document the exact API surface used and migration strategy for future GPUI releases.

A successful compile alone is not sufficient for production adoption.

## Consequences

- Candela continues with framework-neutral domain and application contracts while the isolated compatibility proof is prepared.
- The official crates.io `gpui` package is a viable candidate, not an assumed production dependency.
- The current `gpui_platform` upstream crate is not available on crates.io; platform initialization must follow the selected and tested distribution's API.
- A pinned Zed monorepo dependency remains a fallback with a measurable repository/fetch/build cost.
- `candela-chart` remains reusable and free of GPUI types.

## Revisit criteria

Revisit this ADR after the official `gpui 0.2.2` Windows/Linux proof-of-concept completes, when a coordinated official standalone distribution becomes consumable, or when upstream publishes a compatible `gpui_platform` package and documents its release contract.

## References

- [Official GPUI website](https://gpui.rs/)
- [Official Zed GPUI source](https://github.com/zed-industries/zed/tree/main/crates/gpui)
- [Official GPUI platform crate source](https://github.com/zed-industries/zed/tree/main/crates/gpui_platform)
- [Official GPUI manifest](https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml)
- [Official GPUI platform manifest](https://github.com/zed-industries/zed/blob/main/crates/gpui_platform/Cargo.toml)
- [crates.io: gpui](https://crates.io/crates/gpui)
- [crates.io API: gpui_platform lookup](https://crates.io/api/v1/crates/gpui_platform)
- [Zed repository](https://github.com/zed-industries/zed)
