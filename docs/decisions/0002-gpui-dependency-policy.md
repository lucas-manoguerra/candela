# ADR-0002: Defer GPUI integration until the official dependency path is usable

- Status: Proposed
- Date: 2026-12-07

## Context

GPUI is the intended desktop UI framework for Candela. The published crates.io package `gpui 0.2.2` is older than the current upstream source. The upstream project remains pre-1.0 and has advised downstream users to pin a Git revision while automated releases are prepared. The newly announced standalone repository does not yet contain a consumable Cargo workspace or release.

The alternatives are an outdated published crate, a Git dependency on the large and rapidly changing Zed monorepo, or an unofficial fork with independent compatibility and release policies.

## Proposed decision

Prefer the official standalone GPUI workspace and a coordinated release once they are available. Until then, do not introduce GPUI 0.2.2 or an unofficial fork into the production workspace.

A pinned Git dependency on an exact Zed commit is an acceptable temporary proof-of-concept only after measuring repository/build cost and validating Windows and Linux. It must not use a moving branch and must include a committed lockfile and a documented migration path to the official standalone release.

## Consequences

- The initial application executable remains a bootstrap entry point until the official integration path is validated.
- No dependency on a moving upstream branch is introduced.
- GPUI integration may be delayed by upstream release readiness.
- A later integration must include platform-specific CI prerequisites and input verification, especially trackpad pinch/zoom.

## Revisit criteria

Revisit this ADR when the official `zed-industries/gpui` repository contains its source and Cargo manifests, publishes a coordinated release, and documents supported platform features and MSRV.