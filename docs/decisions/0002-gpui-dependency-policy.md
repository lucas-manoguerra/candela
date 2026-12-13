# ADR-0002: GPUI dependency and integration policy

- Status: Accepted
- Date: 2026-12-07
- Reassessed: 2026-12-13

## Context

GPUI is Candela's selected native desktop UI framework. It is GPU-accelerated, written in Rust, and supports native macOS, Windows, and Linux applications. GPUI is pre-1.0, so releases can contain breaking API changes.

The official standalone project is now available at [zed-industries/gpui](https://github.com/zed-industries/gpui), and the official published `gpui 0.3.0` package is available on crates.io. The 0.3.0 package documentation identifies native desktop support and the Apache-2.0 license. Its release is a distinct distribution from the older 0.2.2 package that was initially evaluated.

## Decision

1. GPUI remains the selected desktop framework.
2. Candela targets the official published `gpui = "=0.3.0"` package. The exact version is recorded in [ADR-0032](0032-gpui-0-3-0-version-selection.md).
3. Validate the exact 0.3.0 package in the isolated smoke-test crate before integrating it into `candela-app`.
4. Do not use a wildcard, floating version, moving Git branch, or unofficial fork.
5. Commit the generated Cargo lockfile for the isolated experiment and use locked builds thereafter.
6. Keep domain types, application state, market-data contracts, storage, and `candela-chart` independent of GPUI. Isolate framework-specific lifecycle, windows, input, and rendering behind application-side adapters.
7. Do not copy examples or APIs from GPUI 0.2.2 or current upstream source without compiling them against the exact 0.3.0 dependency.
8. Record the actual target platforms and backend configurations tested; a successful compile is not evidence of runtime support on all platforms.

## Adoption gates

The isolated proof-of-concept must:

- Resolve and compile the exact `gpui = "=0.3.0"` dependency.
- Generate and commit a lockfile and pass `cargo check --locked`.
- Open and close a native window and render text on Windows, macOS, and Linux.
- Verify event dispatch, focus, pointer capture/release, wheel delta semantics, resize, and high-DPI scaling.
- Verify X11 and Wayland separately where applicable; record unavailable sessions explicitly.
- Record dependency graph size, clean/incremental build time, and resulting binary size.
- Audit the package license and transitive dependency notices.

A successful compile alone is not sufficient for production adoption.

## Consequences

- The framework version is no longer ambiguous: the target is exactly 0.3.0.
- The 0.2.2 experiment is superseded and must not be used as evidence for 0.3.0 compatibility.
- Domain and chart-engine code remain portable and testable without GPUI.
- GPUI upgrades require a deliberate compatibility review because the project is pre-1.0.

## Revisit criteria

Revisit this decision when GPUI 0.3.1 or later is considered, when a platform fails the adoption gate, or when upstream changes its distribution and support contract.

## References

- [GPUI 0.3.0 on docs.rs](https://docs.rs/crate/gpui/0.3.0)
- [Official GPUI repository](https://github.com/zed-industries/gpui)
- [GPUI 0.3.0 package](https://crates.io/crates/gpui/0.3.0)
