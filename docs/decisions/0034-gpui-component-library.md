# ADR-0034: Defer GPUI Component due to GPUI runtime incompatibility

- Status: accepted
- Date: 2026-12-13
- Decision owners: Candela maintainers

## Context

Candela pins the official `gpui = "=0.3.0"` and `gpui_platform = "=0.3.0"` crates. A mature component library is preferable to recreating common controls, focus management, overlays, themes, and docking.

The evaluated `gpui-component` 0.13.0 release does not use the official `gpui` 0.3.0 package. Its workspace pins the renamed `gpui-pre` family to `=0.3.16`, and its default `gpui-pre` feature selects that runtime. Cargo therefore builds two distinct GPUI type universes when combined with Candela's current dependencies.

## Evidence

The first integration attempt was compiled by CI on Ubuntu 24.04, Windows 2025, and macOS 26 Intel. All three targets rejected the integration because the `App`, `Window`, `Context`, `Render`, and `AnyView` types from `gpui-pre 0.3.16` are distinct from the corresponding types in official `gpui 0.3.0`.

The upstream GPUI Kit v0.13.0 workspace manifest explicitly pins:
- `gpui-pre = 0.3.16`
- `gpui-pre-platform = 0.3.16`
- `gpui-pre-macros = 0.3.16`
- related snapshot crates at the same version.

Earlier GPUI Kit releases also use the `gpui-pre` package family from v0.6.0 onward. The v0.5.0 release targets GPUI 0.2.2, not Candela's 0.3.0 runtime.

## Decision

Do not integrate `gpui-component` 0.13.0 into the current application while Candela remains pinned to official GPUI 0.3.0.

- Keep the official GPUI 0.3.0 dependency and platform backends unchanged.
- Do not enable both GPUI runtime families in one application process.
- Do not use transitive dependency overrides or package renaming tricks to disguise the incompatible type identities.
- Continue using GPUI's native primitives for the minimal shell.
- Re-evaluate a mature component library only when it explicitly supports the same official GPUI release, or after a separately reviewed decision to migrate the entire application runtime to a compatible upstream snapshot.

This decision intentionally prefers one coherent runtime and cross-platform correctness over adopting a library whose public APIs cannot compose with the selected GPUI version.

## Consequences

- The component library is not added to the production dependency graph.
- Candela must keep the initial UI layer small and application-focused; common functionality should still be sourced from mature compatible crates where possible.
- Docking, themes, controls, and visual validation remain future work.
- Any future GPUI runtime migration requires its own compatibility, API, CI, and maintenance assessment.

## References

- [GPUI Component 0.13.0 manifest](https://github.com/longbridge/gpui-kit/blob/v0.13.0/crates/component/Cargo.toml)
- [GPUI Kit v0.13.0 workspace dependency pins](https://github.com/longbridge/gpui-kit/blob/v0.13.0/Cargo.toml)
- [GPUI Kit v0.5.0 workspace dependency pins](https://github.com/longbridge/gpui-kit/blob/v0.5.0/Cargo.toml)
- [Official GPUI 0.3.0](https://docs.rs/gpui/0.3.0/gpui/)
