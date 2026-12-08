# ADR-0002: Defer GPUI integration until the official dependency path is usable

- Status: Accepted
- Date: 2026-12-07
- Reassessed: 2026-12-08

## Context

GPUI is the intended desktop UI framework for Candela. The published crates.io package `gpui 0.2.2` is older than the current upstream source. The upstream project remains pre-1.0 and downstream users have needed to pin Git revisions to consume newer implementation changes.

Zed announced a standalone GPUI repository in November 2026. On 2026-12-08, the official `zed-industries/gpui` repository still contains only a README, without a Cargo workspace, source tree, tags, or releases. The crates.io registry still reports `0.2.2` as the latest published version (2025-10-22).

The alternatives are an outdated published crate, a Git dependency on the large and rapidly changing Zed monorepo, or an unofficial fork with independent compatibility and release policies.

## Decision

Prefer the official standalone GPUI workspace and a coordinated release once they are available. Until then, do not introduce GPUI 0.2.2 or an unofficial fork into the production workspace, and do not implement a GPUI-specific adapter against assumed event APIs.

A pinned Git dependency on an exact Zed commit is an acceptable temporary proof-of-concept only after measuring repository/build cost and validating Windows and Linux. It must not use a moving branch and must include a committed lockfile, input/trackpad verification, and a documented migration path to the official standalone release. Keep that proof of concept isolated until its evidence is reviewed.

Application-owned contracts and reusable domain libraries must remain independent of GPUI. Once the official dependency path is usable, isolate GPUI behind a small application-side UI/platform adapter.

## Consequences

- The initial application executable remains a bootstrap entry point until the official integration path or an approved pinned-revision proof of concept is validated.
- No dependency on a moving upstream branch, stale GPUI package, or unofficial fork is introduced.
- GPUI integration may be delayed by upstream release readiness.
- Chart-domain APIs remain reusable and free of GPUI types.
- A later integration must include platform-specific CI prerequisites and input verification, especially pointer capture, wheel units, cancellation, and trackpad pinch/zoom.

## Revisit criteria

Revisit this ADR when the official `zed-industries/gpui` repository contains its source and Cargo manifests, publishes a coordinated release, and documents supported platform features and MSRV. Alternatively, open a separate proof-of-concept task when there is a concrete need to validate a pinned Zed revision against the explicit gates in [the GPUI evaluation](../research/gpui-evaluation.md).
