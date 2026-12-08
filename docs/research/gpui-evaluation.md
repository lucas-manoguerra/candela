# GPUI dependency evaluation

- Audit date: 2026-12-08
- Intended UI framework: GPUI from Zed Industries
- Official standalone project: https://github.com/zed-industries/gpui
- Upstream source currently used for development: https://github.com/zed-industries/zed
- Official documentation: https://gpui.rs/

## Executive decision

**Do not add GPUI to the production workspace yet.** The newly created official standalone repository is not currently consumable: it contains only a README, with no Cargo manifest, source tree, tags, or releases. The latest published crates.io package remains 0.2.2 from October 2025.

This is a dependency-readiness decision, not a rejection of GPUI. Keep the application bootstrap and application-owned integration boundaries independent of GPUI until the official distribution is usable, or until a separately approved pinned-revision proof of concept meets the gates below.

## Findings

### Official standalone repository

The official `zed-industries/gpui` repository is public, but its current main branch has only one commit and a README stating that the project will be available in a few weeks. It does not currently contain:

- A `Cargo.toml` or Cargo workspace.
- Rust source code or platform backend crates.
- Published tags or GitHub releases.
- A standalone dependency and platform-feature contract.

The standalone repository therefore cannot yet serve as a Cargo dependency.

### Published crate versus upstream source

- The latest official `gpui` package on crates.io is `0.2.2`, published on 2025-10-22.
- The crates.io package metadata still reports `0.2.2` as the maximum version.
- The current Zed source tree still declares the `gpui` package as version `0.2.2`, but its in-tree source and platform crates have continued evolving.
- The in-tree implementation is organized around `gpui` and `gpui_platform`, with platform-specific backends and feature selection.
- GPUI remains pre-1.0; breaking changes must be expected and controlled.

The crates.io package is reproducible, but it is not an adequate substitute for the newer source and input behavior required by Candela. A dependency on the Zed monorepo can access newer code, but it introduces repository size, workspace coupling, build cost, and platform-validation risks.

### Platform integration

The current upstream documentation describes the following platform split:

- Windows: Win32 windowing and DirectWrite text; the documented `gpui_platform` setup requires no additional platform feature.
- Linux/FreeBSD: enable at least one supported windowing backend (`wayland` and/or `x11`).
- macOS: Metal rendering; text rasterization requires the documented font support feature.

A cross-platform application must validate the exact dependency features and native system prerequisites on every target. Linux CI will need the development libraries required by the selected backend. Input behavior, including pointer capture, wheel units, trackpad gestures, and pinch zoom, must be verified on real target platforms rather than inferred from API availability.

### License and maturity

The in-tree GPUI manifests declare Apache-2.0. GPUI remains pre-1.0 and actively developed. Before adoption, audit the selected revision and the complete transitive dependency license set, preserve required notices, and document the exact source revision and update policy.

## Risks

1. Using crates.io `gpui = 0.2.2` pins Candela to an older API and input stack.
2. Depending on the Zed monorepo by Git revision couples the build to a large and rapidly changing workspace.
3. Depending on a moving Git branch makes builds non-reproducible and permits unreviewed breaking changes.
4. Unofficial GPUI forks have independent package names, patches, and release policies; they are not interchangeable with official GPUI and are not selected.
5. Enabling a Linux backend without installing and validating its native system dependencies will produce unreliable CI.
6. Implementing a GPUI adapter before selecting and compiling a supported GPUI source revision risks designing against assumed or incompatible event APIs.

## Recommendation and adoption gates

Do not add the stale crates.io `0.2.2` package or an unofficial fork to the production workspace. Do not implement the GPUI-specific input adapter until the dependency source and event contracts are validated.

Prefer the official standalone repository after it contains a complete Cargo workspace, source code, supported platform crates, a coordinated release, and documented MSRV/features.

If development must proceed before then, create a separate, disposable proof of concept against an exact pinned Zed commit. It must:

1. Record the exact upstream commit and full dependency graph.
2. Measure clone/fetch size, clean build time, incremental build time, and resulting binary size.
3. Build on Windows and Linux using documented native prerequisites.
4. Verify pointer capture, wheel delta normalization, axis hit testing, cancellation, and trackpad/pinch behavior on target platforms.
5. Commit a lockfile and document a migration path to the official standalone release.
6. Keep the proof of concept isolated; do not merge it into the production dependency graph until the evidence is reviewed.

Once the official dependency path is stable, isolate GPUI behind a small application-side UI/platform adapter. Keep chart-domain behavior and `candela-chart` free of GPUI types.

## Reassessment record — 2026-12-08

The official standalone repository was checked directly. Its current main branch resolves to commit `8d31300b294f6acc0c5809888bd2ff29e0bb7648` and exposes only a README; no Cargo workspace, source files, tags, or releases are present. The crates.io API reports `0.2.2` as the maximum published version, created on 2025-10-22.

The integration gate is therefore still closed. The next useful action is to monitor the official release and, independently, keep application architecture and chart contracts framework-neutral. No GPUI dependency or GPUI-specific adapter was added in this reassessment.

## References

- https://github.com/zed-industries/gpui
- https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md
- https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml
- https://github.com/zed-industries/zed/blob/main/crates/gpui_platform/Cargo.toml
- https://crates.io/crates/gpui
- https://docs.rs/crate/gpui/latest
- https://github.com/zed-industries/zed/issues/66275
