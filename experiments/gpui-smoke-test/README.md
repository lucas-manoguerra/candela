# GPUI Kit cross-platform consumer smoke test

This isolated consumer crate validates the exact GPUI Kit source revision selected for Candela's desktop application. It is deliberately outside the production Cargo workspace.

## Pinned dependency

The manifest uses the GPUI Kit package from the immutable upstream revision:

```toml
gpui = { package = "gpui-kit", git = "https://github.com/longbridge/gpui-kit", rev = "dc8c190254a760486632b5a8f819ae7d9e360c2d", default-features = false, features = ["gpui-pre", "component", "assets", "x11"] }
```

The dependency key `gpui` is a Rust crate alias for package `gpui-kit`; it is not a direct declaration of the crates.io `gpui` package. The pinned GPUI Kit revision is expected to use the official GPUI runtime at exactly 0.3.0. See [ADR-0002](../../docs/decisions/0002-gpui-dependency-policy.md), [ADR-0032](../../docs/decisions/0032-gpui-0-3-0-version-selection.md), [ADR-0034](../../docs/decisions/0034-gpui-component-library.md), and [ADR-0073](../../docs/decisions/0073-gpui-kit-pinned-integration-and-runtime-version.md).

Do not substitute the published `gpui-component 0.13.0` artifact or a moving Git branch. Its runtime compatibility differs from the pinned source revision.

## Run

From this directory:

```sh
cargo check --locked
cargo run --locked
```

The committed lockfile records the exact dependency resolution. It includes optional and platform-specific packages as well as the target's active dependency graph; do not infer that every lockfile entry is compiled.

To inspect the runtime graph for a target:

```sh
cargo tree --locked -e features -i gpui
cargo tree --locked -e features -i gpui-pre
```

Confirm that the target uses the official GPUI 0.3.0 API and does not compile/link the incompatible GPUI Pre 0.3.16 runtime into the same application.

## Platform validation

Run on each supported target and record OS version, Rust version, GPU/backend, result, and required system packages.

| Platform | Compile | Native window | Text rendering | Resize / close | High DPI |
| --- | --- | --- | --- | --- | --- |
| Windows 10/11 | Pending | Pending | Pending | Pending | Pending |
| macOS | Pending | Pending | Pending | Pending | Pending |
| Linux (X11) | Pending | Pending | Pending | Pending | Pending |
| Linux (Wayland) | Pending | Pending | Pending | Pending | Pending |

A successful `cargo check` alone does not pass the adoption gate. Verify startup, window lifecycle, rendering, resize, close, focus, pointer input, wheel semantics, and high-DPI scaling on real native sessions.

## Production adoption gate

The pinned revision has been compiled as part of the Candela application CI, but native runtime checks remain separate. Before changing the revision or upgrading GPUI:

1. Inspect the target-specific dependency tree for both `gpui` and `gpui-pre`.
2. Confirm the exact runtime and component-library source revisions.
3. Run the app and verify native window startup, component rendering, focus, keyboard input, and docking behavior on supported platforms.
4. Review the dependency graph, build time, binary size, and license notices.
5. Keep GPUI-specific integration in `candela-app`; keep domain, storage, and `candela-chart` independent of GPUI.
