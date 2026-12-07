# Contributing

## Development principles

- Keep changes focused and responsibilities explicit.
- Do not commit directly to `main`; use a task branch and pull request.
- Prefer small modules and cohesive APIs over speculative abstractions.
- Avoid `unsafe`; any proposed use must include a written safety argument and focused review.
- Add tests for observable behavior and update documentation with functional changes.

## Local checks

Install stable Rust with `rustfmt` and `clippy`, then run:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-targets --all-features
cargo test --workspace --all-targets --all-features
cargo doc --workspace --no-deps
```

## Branches and commits

Use descriptive branches such as `feat/chart-workspace` or `fix/data-validation`.
Use Conventional Commit-style messages (`feat:`, `fix:`, `docs:`, `test:`, `chore:`).
Every pull request should explain motivation, scope, validation, risks, and documentation impact.
