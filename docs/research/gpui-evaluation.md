# GPUI dependency evaluation

- Audit date: 2026-12-07
- Intended UI framework: GPUI from Zed Industries
- Official project: <https://github.com/zed-industries/gpui>
- Official documentation: <https://gpui.rs/>

## Findings

### Published crate versus upstream source

- The latest official `gpui` crate visible on crates.io/docs.rs is `0.2.2`, published on 2025-10-22.
- The `gpui` manifest inside the Zed source tree still reports version `0.2.2`, but the in-tree implementation has moved ahead of that published snapshot.
- The upstream repository is pre-1.0 and explicitly warns that breaking changes are expected.
- A Zed maintainer stated in issue #66275 that, until automated releases are available, downstream projects need to pin a Git revision to use the newer implementation.
- The newer source includes a platform-crate split and input changes such as `PinchEvent`; the older crates.io snapshot does not expose the same input behavior.

### Standalone repository status

Zed announced a standalone GPUI repository in November 2026. As audited on 2026-12-07, `zed-industries/gpui` contains only a short README, with no Cargo workspace manifest, source tree, tags, or releases. The latest Zed commit has begun planning releases from that standalone repository, but the standalone source is not yet consumable.

### Platform integration

The current in-tree integration separates the GPUI facade from `gpui_platform` and concrete platform backends. The upstream README describes:

- Windows: Win32 windowing and DirectWrite text; no additional platform feature is required in the documented setup.
- Linux/FreeBSD: enable at least one supported windowing backend (`wayland` and/or `x11`).
- macOS: Metal rendering; text rasterization requires the documented font support feature.

A cross-platform application must validate the exact feature set and system dependencies on every target. Linux CI will need the native development libraries required by the selected backend.

### License and maturity

The in-tree GPUI manifests declare Apache-2.0. The framework remains pre-1.0 and actively developed, so dependency updates can carry source and API breakage. Candela must preserve required notices for any GPUI code it consumes under that license and audit the full transitive dependency licenses before release.

## Risks

1. Using crates.io `gpui = 0.2.2` would pin Candela to a substantially older API and input stack.
2. Depending on the Zed monorepo by Git revision provides newer APIs but couples the build to a very large, rapidly changing repository and its workspace dependency graph.
3. Depending on an unpinned branch would make builds non-reproducible and could introduce breaking changes without a controlled update.
4. Unofficial GPUI forks have independent package names, patches, and release policies; they are not interchangeable with the upstream project and are not selected by this evaluation.
5. A Linux CI job that only installs Rust is insufficient once GPUI's native Linux backend is enabled.

## Recommendation

Do not add the stale crates.io `0.2.2` package or an unofficial fork to the application at this stage. Re-evaluate when the official standalone repository contains a complete Cargo workspace and a coordinated release.

If development must proceed before then, perform a separate, disposable proof of concept against an exact, pinned upstream Zed commit. Require a Windows build, a Linux build with documented system packages, input/trackpad verification, a recorded dependency graph, and a lockfile before accepting that temporary integration. Do not merge a moving Git branch or hide the integration behind an unverified abstraction.

Once the official dependency path is stable, isolate it behind a small application-side UI/platform adapter so the rest of Candela does not depend directly on GPUI types.

## References

- <https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md>
- <https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml>
- <https://github.com/zed-industries/zed/blob/main/crates/gpui_platform/Cargo.toml>
- <https://github.com/zed-industries/zed/issues/66275>
- <https://github.com/zed-industries/gpui>
- <https://docs.rs/crate/gpui/latest>