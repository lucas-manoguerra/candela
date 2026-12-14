# ADR-0073: Pin GPUI Kit while retaining the official GPUI 0.3.0 runtime

- Status: Accepted
- Date: 2026-12-14
- Related: ADR-0002, ADR-0032, ADR-0034, issue #123

## Context

Candela's accepted framework baseline is the official GPUI 0.3.0 runtime. The application also needs a reusable component and docking library. The published GPUI Component 0.13.0 artifact was rejected in ADR-0034 because it resolves a separate `gpui-pre 0.3.16` runtime that is incompatible with the official GPUI 0.3.0 types.

ADR-0034 selected the GPUI Kit upstream revision `dc8c190254a760486632b5a8f819ae7d9e360c2d` as the candidate for consumer integration. The production app and isolated smoke-test manifest now pin that exact revision:

```toml
gpui = { package = "gpui-kit", git = "https://github.com/longbridge/gpui-kit", rev = "dc8c190254a760486632b5a8f819ae7d9e360c2d", default-features = false, features = ["gpui-pre", "component", "assets", "x11"] }
```

Here, the dependency key `gpui` is a Rust crate alias for the `gpui-kit` package. It is not a direct dependency declaration for the crates.io `gpui` package. The pinned GPUI Kit revision depends on the official `gpui` runtime; the application uses the facade and component APIs exposed by GPUI Kit.

The isolated smoke-test lockfile contains the official registry package `gpui 0.3.0` and also records `gpui-pre 0.3.16` and related platform packages. Cargo lockfiles can include optional/platform dependencies that are not compiled for a particular target. Their presence alone neither proves nor disproves that the incompatible runtime is active in a target's resolved feature graph. That must be checked with Cargo's target-specific dependency tree.

## Decision

1. Retain the exact GPUI Kit Git revision `dc8c190254a760486632b5a8f819ae7d9e360c2d` for the app's current component/docking integration.
2. Retain the official crates.io GPUI runtime at exactly `0.3.0`; do not introduce a second GPUI runtime or mix GPUI 0.3.0 and GPUI Pre 0.3.16 API types.
3. Keep the dependency scoped to `candela-app`. Domain, storage, ingestion, and `candela-chart` remain GPUI-independent.
4. Do not replace the pinned Git revision with a moving branch, floating version, or published `gpui-component 0.13.0` artifact.
5. Treat the GPUI Kit Git revision and the official GPUI runtime version as two distinct parts of the dependency decision. The old ADR wording that appears to require the app manifest to declare `gpui = "=0.3.0"` directly is clarified by this decision.
6. Do not change the production manifest or lockfile as part of this architecture decision. Any future revision change requires a dedicated migration PR and updated lockfile.

## Required dependency-graph validation

Before upgrading GPUI Kit or changing the runtime, run the following against each supported target/toolchain and record the output in the PR:

```sh
cargo tree --locked --manifest-path experiments/gpui-smoke-test/Cargo.toml -e features -i gpui
cargo tree --locked --manifest-path experiments/gpui-smoke-test/Cargo.toml -e features -i gpui-pre
cargo tree --locked -p candela-app -e features -i gpui
cargo tree --locked -p candela-app -e features -i gpui-pre
```

The dependency graph must show one active GPUI runtime API family for the target. A lockfile entry by itself is not a failure; an active dependency path that compiles and links the incompatible `gpui-pre 0.3.16` runtime into the app is a failure requiring a new compatibility decision.

The existing repository CI run `49363557261` completed the configured Linux MSRV and stable quality jobs successfully, including application compilation. This is useful compile evidence for the pinned revision, but it does not replace the explicit target-specific dependency-tree check or native runtime testing.

## Consequences

- The current application dependency is understood as GPUI Kit at one immutable revision, exposing the official GPUI 0.3.0 runtime API.
- ADR-0002 and ADR-0032 remain the runtime-version policy; this ADR clarifies that GPUI Kit is the app-facing integration package.
- ADR-0034 remains the rationale for rejecting the published 0.13.0 artifact and selecting the pinned source revision.
- The smoke-test README must describe the actual GPUI Kit dependency rather than claiming its manifest directly depends on `gpui = "=0.3.0"`.
- Future component-library upgrades require a fresh dependency-tree audit, compilation, and platform validation.

## References

- [GPUI Kit pinned revision](https://github.com/longbridge/gpui-kit/tree/dc8c190254a760486632b5a8f819ae7d9e360c2d)
- [GPUI 0.3.0 package](https://docs.rs/crate/gpui/0.3.0)
- [ADR-0002: GPUI dependency and integration policy](0002-gpui-dependency-policy.md)
- [ADR-0032: Select GPUI 0.3.0](0032-gpui-0-3-0-version-selection.md)
- [ADR-0034: Evaluate GPUI Kit against the official GPUI runtime](0034-gpui-component-library.md)
