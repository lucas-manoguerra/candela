# GPUI dependency evaluation

- Audit date: 2026-12-08
- Selected framework: GPUI from Zed Industries
- Official documentation: https://gpui.rs/
- Upstream source: https://github.com/zed-industries/zed/tree/main/crates/gpui
- Platform integration source: https://github.com/zed-industries/zed/tree/main/crates/gpui_platform
- Upstream revision inspected: `bfd215d8096f3d7fbcceb0e3e370b0781bc0bf85`

## Executive decision

**GPUI is the selected framework, and its official source and a published official crate both exist. Production integration remains gated on an isolated Windows/Linux proof-of-concept.** The previous audit incorrectly treated the lack of a usable standalone `zed-industries/gpui` repository as evidence that GPUI itself was unavailable. The official website and Zed monorepo are the correct source of truth.

The currently published `gpui 0.2.2` package is a candidate for direct integration. The separate upstream `gpui_platform` package is not published on crates.io, despite being present in the Zed workspace and referenced by the current upstream README. The website and package examples also need to be reconciled against the exact selected version.

## Distribution and source findings

### Official website

[gpui.rs](https://gpui.rs/) describes GPUI as a fast, hybrid immediate/retained, GPU-accelerated Rust UI framework from the creators of Zed and Delta. It links its core documentation and API source to the Zed repository. The site's example uses `Application::new()`.

The site states that GPUI remains tied to Zed for the near future. Therefore, `gpui.rs` is the official documentation entry point, not proof of an independent Cargo distribution.

### Published official crate

The crates.io API reports:

- Package: `gpui`
- Maximum published version: `0.2.2`
- Version publication date: `2025-10-22`
- Repository: `https://github.com/zed-industries/zed`
- License: Apache-2.0
- Not yanked

The downloaded published source for `gpui 0.2.2` contains platform implementations and exposes `Application::new()`. Its default features include `font-kit`, `wayland`, `x11`, and `windows-manifest`; target-specific dependencies select the native platform implementation. The package source footprint in the local Cargo registry was approximately 7.96 MB (uncompressed source files, not the full dependency/build footprint).

The current upstream `crates/gpui/Cargo.toml` still declares package version `0.2.2`, but its source and dependency graph have evolved since the published archive. A matching version string does not guarantee byte-for-byte or API equivalence.

### `gpui_platform` availability

The current Zed workspace contains a `gpui_platform` package at version `0.1.0`, which selects platform-specific crates and features. However, the crates.io API lookup for `gpui_platform` returns `crate does not exist`.

This creates a documentation/distribution mismatch:

- `gpui.rs` demonstrates `Application::new()`.
- The current upstream GPUI README demonstrates `gpui_platform::application()` and lists both `gpui` and `gpui_platform` as dependencies.
- The published `gpui 0.2.2` source contains its own platform implementation.
- The separate `gpui_platform` package is available in the upstream workspace, not as a crates.io package at this audit date.

Do not combine examples from different source revisions without compiling them against the selected dependency.

### Upstream monorepo coupling

The inspected upstream `main` revision was `bfd215d8096f3d7fbcceb0e3e370b0781bc0bf85`. Its workspace includes `gpui`, `gpui_platform`, and multiple backend crates such as `gpui_linux`, `gpui_windows`, and `gpui_macos`. These crates use shared workspace dependencies and path relationships.

GitHub repository metadata reports approximately 567,310 KB for the Zed repository. This is not a measured Cargo clone/fetch size. Before using a Git dependency, measure the actual checkout/fetch behavior in a clean environment. A Git dependency should be pinned to a full commit SHA; a moving branch is not reproducible.

## Compatibility proof-of-concept status

An isolated Windows sample was created outside the Candela workspace using:

```toml
[dependencies]
gpui = "=0.2.2"
```

The sample uses the `Application::new()` and `Render` APIs shown by the official website and the published crate's `hello_world` example. It has not yet passed `cargo check`: dependency resolution stalled while Cargo updated the crates.io index, and offline resolution then reported that `ashpd` was not cached. This is an environment/network limitation; no compile or runtime result is claimed.

Required follow-up validation:

1. Retry dependency resolution in a network-enabled environment.
2. Compile and open a native window on Windows.
3. Compile and run on Linux with the documented native development packages and appropriate windowing backend.
4. Record clean/incremental build times, dependency graph, binary size, and actual fetch size.
5. Exercise input, focus, pointer capture, wheel units, cancellation, resize, and high-DPI behavior.
6. Audit the selected package and complete transitive license set.

## Risks

1. GPUI is pre-1.0; downstream code must isolate framework-specific APIs and expect breaking changes.
2. The published package and current upstream source may differ despite sharing version `0.2.2`.
3. `gpui_platform` is not published on crates.io; assuming it is installable will fail dependency resolution.
4. A Git dependency on Zed may impose substantial fetch, workspace, and build costs.
5. Linux backends require native system libraries and a graphical session for runtime tests.
6. Compiling a window is not enough: input semantics and chart interaction must be validated on target hardware.

## Recommendation

Continue with the official published `gpui = "=0.2.2"` as the first isolated candidate. Do not add it to `candela-app` yet. If the package proves incompatible or misses required behavior, create a separate experiment pinned to an exact Zed revision and measure its real cost before considering it.

Once the candidate passes all adoption gates, introduce it in `candela-app` only, behind small application-side adapters. Keep `candela-domain` and `candela-chart` independent from GPUI.

## References

- https://gpui.rs/
- https://github.com/zed-industries/zed/tree/main/crates/gpui
- https://github.com/zed-industries/zed/tree/main/crates/gpui_platform
- https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml
- https://github.com/zed-industries/zed/blob/main/crates/gpui_platform/Cargo.toml
- https://crates.io/crates/gpui
- https://crates.io/api/v1/crates/gpui_platform
