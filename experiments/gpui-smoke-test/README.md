# GPUI cross-platform smoke test

This isolated compatibility experiment targets the official published `gpui = 0.3.0` crate. It is deliberately outside the production Cargo workspace and is not the production desktop shell.

## Why it is isolated

GPUI 0.3.0 is the selected framework version, but GPUI remains pre-1.0 and may introduce breaking changes. Validate the exact published package and its platform behavior before adopting it in `candela-app`. See [ADR-0002](../../docs/decisions/0002-gpui-dependency-policy.md), [ADR-0032](../../docs/decisions/0032-gpui-0-3-0-version-selection.md), and the [GPUI evaluation](../../docs/research/gpui-evaluation.md).

The dependency is pinned exactly. Do not replace it with a wildcard, moving branch, unofficial fork, or a different GPUI release without an explicit architecture decision.

## Run

From this directory:

```sh
cargo check
cargo run
```

After Cargo resolves the package, commit the generated `Cargo.lock` and use `cargo check --locked` / `cargo run --locked` for reproducible builds.

## Platform validation

Run the same commands on each target and record OS version, Rust version, GPU/backend, result, and required system packages.

| Platform | Compile | Native window | Text rendering | Resize / close | High DPI |
| --- | --- | --- | --- | --- | --- |
| Windows 10/11 | Pending | Pending | Pending | Pending | Pending |
| macOS | Pending | Pending | Pending | Pending | Pending |
| Linux (X11) | Pending | Pending | Pending | Pending | Pending |
| Linux (Wayland) | Pending | Pending | Pending | Pending | Pending |

A successful `cargo check` alone does not pass the adoption gate. Verify startup, window lifecycle, rendering, resize, close, focus, pointer input, wheel semantics, and high-DPI scaling on real native sessions.

## Production adoption gate

Only after the platform checks pass should we:

1. Confirm the exact 0.3.0 package/API and its license notices.
2. Review the resolved dependency graph and commit the lockfile.
3. Add the exact validated dependency to the production workspace.
4. Introduce a small GPUI adapter in `candela-app`; keep domain, storage, and `candela-chart` independent of GPUI.
