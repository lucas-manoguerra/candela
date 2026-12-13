# GPUI cross-platform smoke test

This is an isolated compatibility experiment for the official published `gpui = 0.2.2` crate. It is deliberately outside the production Cargo workspace and must not be treated as the production desktop shell.

## Why it is isolated

GPUI is the selected desktop framework, but it is pre-1.0 and the published crate must be validated against the actual target platforms before the application takes a dependency on it. See [ADR-0002](../../docs/decisions/0002-gpui-dependency-policy.md) and the [GPUI evaluation](../../docs/research/gpui-evaluation.md).

Do not add this dependency to `candela-app`, introduce `gpui_platform` from an unpinned Git source, or replace this exact version with a moving branch as part of this experiment.

## Run

From this directory:

```sh
cargo check
cargo run
```

The first run requires network access to resolve and download the crate and its dependencies. After the first successful resolution, keep the generated `Cargo.lock` committed and use `cargo check --locked` / `cargo run --locked` for subsequent reproducible runs.

## Platform validation

Run the same commands on each target and record the OS version, Rust version, GPU/backend, result, and any required system packages.

| Platform | Compile | Native window | Text rendering | Resize / close | High DPI |
| --- | --- | --- | --- | --- | --- |
| Windows 10/11 | Pending | Pending | Pending | Pending | Pending |
| macOS | Pending | Pending | Pending | Pending | Pending |
| Linux (X11) | Pending | Pending | Pending | Pending | Pending |
| Linux (Wayland) | Pending | Pending | Pending | Pending | Pending |

A successful `cargo check` alone does not pass the adoption gate. Verify startup, window lifecycle, rendering, resize, close, focus, pointer input, wheel semantics, and high-DPI scaling on real native sessions.

## Production adoption gate

Only after all required platform checks pass should we:

1. Reassess ADR-0002 with measured build/fetch costs and license review.
2. Add the exact validated dependency and lockfile to the production workspace.
3. Introduce a small GPUI adapter in `candela-app`; keep domain, storage, and `candela-chart` independent of GPUI.
