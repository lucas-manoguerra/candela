# GPUI dependency evaluation

- Audit date: 2026-12-13
- Selected framework: GPUI 0.3.0
- Official documentation: https://gpui.rs/
- Official standalone source: https://github.com/zed-industries/gpui
- Published package: https://crates.io/crates/gpui/0.3.0

## Executive decision

**Candela targets the official published `gpui = "=0.3.0"` package.** This replaces the earlier 0.2.2 candidate. The exact package is being validated in an isolated smoke-test crate before production integration.

## Distribution findings

The official GPUI project has a standalone repository and publishes the `gpui` crate. The docs.rs 0.3.0 package page describes GPUI as a GPU-accelerated Rust UI framework with native macOS, Windows, and Linux support, and identifies Apache-2.0 licensing.

The framework remains pre-1.0 and tracks current stable Rust without promising a stable MSRV. Candela should therefore keep framework APIs at the application boundary and pin the Rust toolchain and dependency graph used by CI.

GPUI 0.3.0 is a new package line compared with the previously evaluated 0.2.2 release. Do not infer API or runtime compatibility from a successful build of 0.2.2.

## Compatibility proof-of-concept

The isolated sample now targets the exact package:

```toml
[dependencies]
gpui = "=0.3.0"
```

Validation still required:

1. Resolve and compile GPUI 0.3.0 with a generated lockfile.
2. Pass `cargo check --locked`.
3. Open a native window and render text on Windows, macOS, and Linux.
4. Exercise input, focus, pointer capture, wheel units, resize, close, and high-DPI behavior.
5. Verify Linux X11 and Wayland sessions independently where available.
6. Record clean/incremental build time, dependency graph, binary size, and license notices.

A successful compile is necessary but not sufficient for production adoption.

## Risks

1. GPUI is pre-1.0; public API changes may require downstream migration.
2. The framework's latest stable Rust requirement may move; the pinned toolchain must be checked against upstream requirements.
3. Linux requires native development libraries and a graphical session for runtime testing.
4. Compile success does not prove correct event semantics or GPU behavior on target hardware.
5. The framework's renderer is not the Candela chart renderer. `candela-chart` remains responsible for chart geometry, data transforms, and chart interactions; GPUI hosts the desktop UI and GPU integration boundary.

## Recommendation

Continue with the exact official `gpui = "=0.3.0"` package in the isolated smoke test. Once it passes the adoption gates, integrate it into `candela-app` behind a small adapter. Keep `candela-domain`, market-data contracts, storage, and `candela-chart` independent of GPUI.

## References

- https://gpui.rs/
- https://github.com/zed-industries/gpui
- https://docs.rs/crate/gpui/0.3.0
- https://crates.io/crates/gpui/0.3.0
