# Development setup

## Requirements

- Windows 10/11 for local desktop development (the application architecture remains cross-platform).
- Stable Rust toolchain with `rustfmt` and `clippy` components.
- Git and GitHub CLI (`gh`) for repository workflows.

## Verify the workspace

From the repository root:

```powershell
rustc --version
cargo --version
cargo fmt --all -- --check
cargo check --workspace --all-targets --all-features
cargo test --workspace --all-targets --all-features
```

## Build and run

```powershell
cargo build --workspace
cargo run -p candela-app
```

The current executable is only a bootstrap entry point. A real GPUI application shell will be added after validating the supported GPUI release, platform requirements, and license compatibility.
