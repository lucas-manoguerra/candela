# GPUI dependency evaluation

- Audit date: 2026-12-14
- Runtime baseline: official GPUI 0.3.0
- App-facing component library: GPUI Kit pinned to `dc8c190254a760486632b5a8f819ae7d9e360c2d`
- Official documentation: https://gpui.rs/
- Official standalone source: https://github.com/zed-industries/gpui
- Published runtime package: https://crates.io/crates/gpui/0.3.0
- Component library source: https://github.com/longbridge/gpui-kit/tree/dc8c190254a760486632b5a8f819ae7d9e360c2d

## Executive decision

Candela retains the official GPUI 0.3.0 runtime and uses the pinned GPUI Kit source revision as the application-facing component/docking layer. These are distinct dependency decisions:

- Runtime API family: official crates.io `gpui 0.3.0`.
- App component facade: GPUI Kit Git revision `dc8c190254a760486632b5a8f819ae7d9e360c2d`.

The production app manifest aliases package `gpui-kit` as the Rust dependency name `gpui`. This does not mean that the app directly declares the crates.io `gpui` package. See [ADR-0073](../decisions/0073-gpui-kit-pinned-integration-and-runtime-version.md).

## Distribution findings

The official GPUI project publishes the `gpui` runtime package. Candela's runtime baseline remains exactly 0.3.0; GPUI is pre-1.0, so downstream integration must remain isolated in `candela-app`.

The published GPUI Component 0.13.0 artifact is rejected by [ADR-0034](../decisions/0034-gpui-component-library.md) because its default runtime selection is incompatible with the official GPUI 0.3.0 types.

The pinned GPUI Kit source revision was selected as the candidate for consumer integration and is now used by both `candela-app` and the isolated smoke-test crate. Do not treat that Git revision as interchangeable with the published 0.13.0 package or a moving upstream branch.

## Lockfile and dependency-graph interpretation

The smoke-test lockfile records:

- `gpui 0.3.0` from the crates.io registry.
- `gpui-kit 0.13.0` from the pinned Git revision.
- `gpui-pre 0.3.16` and related platform packages.

Cargo lockfiles may retain optional and platform-specific packages that are not compiled for the current target. Therefore, the presence of `gpui-pre 0.3.16` in Cargo.lock is not by itself proof that the incompatible runtime is active. Conversely, the lockfile's presence of `gpui 0.3.0` is not sufficient proof that no second runtime API family is active.

For each supported target, inspect:

```sh
cargo tree --locked -e features -i gpui
cargo tree --locked -e features -i gpui-pre
```

The target's active graph must use one compatible runtime API family. If the incompatible GPUI Pre runtime is active in the same app, stop and create a new compatibility decision rather than mixing types.

## Existing evidence

The production app and isolated smoke-test manifests pin the same GPUI Kit Git revision. Repository CI run `49363557261` completed the configured Linux MSRV and stable quality jobs successfully, including formatting, Clippy, workspace compilation, tests, and documentation build.

That is compile evidence for the pinned source in the repository's configured Linux jobs. It is not proof of native window behavior on Windows/macOS or Linux Wayland, nor does it replace target-specific `cargo tree` inspection.

## Risks and remaining validation

1. GPUI is pre-1.0; API changes can require downstream migration.
2. The component library is pinned to a Git revision rather than a published compatible release.
3. The lockfile contains GPUI Pre 0.3.16 platform/optional packages; inspect the active feature graph per target.
4. Linux requires native development libraries and a graphical session for runtime testing.
5. Compile success does not prove correct event semantics, focus, docking, GPU behavior, or high-DPI handling on target hardware.
6. The framework renderer is not the Candela chart renderer. `candela-chart` remains responsible for chart geometry, transforms, and renderer-neutral scenes; GPUI hosts the desktop UI and translates those scenes.

## Recommendation

Keep the exact GPUI Kit revision and official GPUI 0.3.0 runtime baseline until a dedicated upgrade decision is reviewed. Do not change Cargo manifests or lockfiles without a separate implementation issue and CI-backed migration PR.

## References

- https://gpui.rs/
- https://github.com/zed-industries/gpui
- https://docs.rs/crate/gpui/0.3.0
- https://github.com/longbridge/gpui-kit/tree/dc8c190254a760486632b5a8f819ae7d9e360c2d
