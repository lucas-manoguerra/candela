# ADR-0033: Native GPUI desktop shell

- Status: Accepted
- Date: 2026-12-13

## Context

The exact GPUI 0.3.0 package has passed isolated compilation on Ubuntu, Windows, macOS Intel, and macOS Apple Silicon. The production application entry point is still a logging-only bootstrap. Candela needs a native composition root without coupling its domain, storage, ingestion, or chart engine to GPUI.

## Decision

1. Integrate the exact published `gpui = "=0.3.0"` and `gpui_platform = "=0.3.0"` dependencies only in `candela-app`.
2. Start the GPUI application from the existing executable entry point and open one native root window.
3. Keep the root view in the application crate. The initial shell defines only the top-level workspace, watchlist region, chart workspace region, and connection-status region; it does not implement market data or chart rendering.
4. Preserve structured logging initialization before starting the native event loop.
5. Validate the complete application target on Windows, macOS Intel, and Linux in CI. Keep GPUI's native Linux system dependencies explicit. Apple Silicon remains a supported user platform, but is not a required CI runner.
6. Keep `candela-domain`, `candela-storage`, `candela-ingestion`, and the independent `candela-chart` library free of GPUI dependencies.

## Consequences

- `candela-app` becomes the sole GPUI integration boundary and executable composition root.
- The application now opens a native window instead of exiting after startup diagnostics.
- The shell is intentionally a structural starting point; feature panels will replace the initial placeholders incrementally.
- GPUI updates remain localized to the application crate and its platform build workflow.

## Validation

- `cargo fmt --all -- --check`
- `cargo check --locked -p candela-app` on Ubuntu, Windows, and macOS Intel.
- Workspace Clippy, tests, and documentation on the stable toolchain and declared MSRV.
