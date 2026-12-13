# ADR-0032: Select GPUI 0.3.0

- Status: Accepted
- Date: 2026-12-13

## Context

Candela has selected GPUI as its native Rust desktop UI framework for Windows, macOS, and Linux. The initial compatibility experiment targeted the published 0.2.2 package. The project now has an official standalone repository and a published 0.3.0 package, and the product owner has explicitly selected version 0.3.0.

GPUI remains pre-1.0. The exact package must be validated rather than assuming compatibility from the earlier 0.2.2 smoke test.

## Decision

- Use the official crates.io package with an exact version requirement: `gpui = "=0.3.0"`.
- Use 0.3.0 for the isolated compatibility experiment and, after passing adoption gates, for the production desktop shell.
- Do not use GPUI 0.2.x, floating semver requirements, moving Git branches, or unofficial forks.
- Generate and commit the experiment's Cargo.lock; subsequent CI and local verification use `--locked`.
- Keep GPUI types out of Candela's domain, market-data, persistence, and chart-engine crates.

## Validation gates

Before production integration:

1. `cargo check --locked` succeeds for the isolated sample.
2. Native window startup, text rendering, resize, close, and focus are verified on Windows, macOS, and Linux.
3. Linux X11 and Wayland are tested separately when the sessions are available.
4. Pointer, keyboard, wheel, and high-DPI behavior are checked on real native sessions.
5. Build time, dependency graph, binary size, and license notices are recorded.

A compile-only pass does not establish native runtime compatibility.

## Consequences

- GPUI 0.3.0 is the single version baseline for new Candela UI code.
- The earlier 0.2.2 smoke-test attempt is superseded and is not evidence for 0.3.0.
- GPUI-specific code remains isolated behind application-side adapters to reduce the impact of pre-1.0 API changes.

## References

- [GPUI 0.3.0 package documentation](https://docs.rs/crate/gpui/0.3.0)
- [Official GPUI repository](https://github.com/zed-industries/gpui)
