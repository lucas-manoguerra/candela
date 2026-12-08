# ADR-0012: Exact decimal financial market values

- Status: Accepted
- Date: 2026-12-08

## Context

Candela needs a financial domain representation for prices and traded volume before implementing timestamped market bars and OHLC aggregation. Binary floating-point values are useful for chart coordinates and rendering, but they are not an appropriate source of truth for exact financial values.

The independent `candela-chart` library currently accepts `f64`-based `Ohlc` values and validated time-series observations. `candela-domain` must remain independent of that library and must not expose chart-specific numeric types. The workspace MSRV is Rust 1.85.

## Dependency evaluation

- `rust_decimal` 1.43.0 provides pure-Rust decimal arithmetic with a 96-bit coefficient and scale, supporting approximately 28 to 29 significant decimal digits. Its declared MSRV is 1.67.1 and its license is MIT. This fits the workspace MSRV and common financial price/volume ranges while keeping decimal values compact and allocation-free.
- `fastnum` 0.7.5 offers fixed-size decimal representations and no-allocation values, but its current MSRV is Rust 1.94 and the crate is pre-1.0. It is not compatible with the workspace MSRV policy.
- `bigdecimal` 0.4.11 provides arbitrary precision, but uses dynamically sized big integers and allows unbounded value growth. That flexibility and allocation behavior are unnecessary for the current bounded market-value model; its upstream documentation also notes an ongoing rewrite.

## Decision

- Add `rust_decimal` 1.43.0 as a workspace dependency and use only its `std` feature. Disable default features to avoid enabling optional serialization integrations that are not currently required.
- Keep `Decimal` private behind `Price` and `Volume` domain newtypes. Do not expose the third-party decimal type in public domain signatures.
- Allow signed `Price` values because negative traded prices are valid for some instruments.
- Require `Volume` to be non-negative. Zero is valid; checked addition reports overflow rather than saturating or wrapping.
- Add `Ohlc` with exact decimal prices and validate `high >= open`, `high >= close`, `high >= low`, `low <= open`, and `low <= close`.
- Add `Ohlcv` as the composition of validated `Ohlc` prices and non-negative `Volume`.
- Parse plain base-10 decimal notation and validate the fractional scale before calling the backend parser, preventing implicit scale reduction. Do not round, quantize, or silently coerce values at ingestion. Inputs outside the supported decimal precision/range are rejected.
- Provide explicitly named lossy `to_f64_lossy` conversions for the future application-owned chart adapter. The resulting `f64` values are presentation-only and must never be used for financial calculations, persistence, or comparisons.
- Keep instrument identity, timestamps, timeframe membership, provider payloads, and bar aggregation outside these numeric value types. They will be composed in later market-data contracts.
- Do not add `rust_decimal` to `candela-chart`, and do not make either domain or chart depend on the other.

## Consequences

- Financial prices and volumes preserve decimal values within the documented 96-bit/scale limits.
- The domain API can evolve its decimal implementation without exposing `rust_decimal` as a public dependency contract.
- Values requiring more precision or range than this representation supports must be rejected until a measured requirement justifies a different numeric backend.
- The chart adapter must explicitly convert to `f64`, accepting display precision loss at that boundary only.
- Decimal addition is checked where aggregation could overflow; saturation is not used for financial volume.

## Validation

Unit and integration tests cover exact parsing and scaled construction, negative prices, non-negative volume including signed zero, checked volume overflow, invalid OHLC relationships, and OHLCV composition. The workspace is validated against stable Rust and Rust 1.85.

## References

- [rust_decimal 1.43.0 documentation](https://docs.rs/rust_decimal/1.43.0/rust_decimal/).
- [fastnum 0.7.5 documentation](https://docs.rs/fastnum/0.7.5/fastnum/).
- [bigdecimal 0.4.11 documentation](https://docs.rs/bigdecimal/0.4.11/bigdecimal/).
