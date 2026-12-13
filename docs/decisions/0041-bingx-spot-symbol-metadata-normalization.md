# ADR-0041: BingX Spot symbol metadata normalization

- Status: Accepted
- Date: 2026-12-09

## Context

BingX exposes public Spot trading-pair specifications through `GET /openApi/spot/v1/common/symbols`. The response contains a `data.symbols` collection with a `BASE-QUOTE` symbol, quantity and notional bounds, price and quantity increments, and a numeric status. The provider returns decimal constraints as JSON numbers (including scientific notation), rather than consistently encoding them as strings. Converting these values through binary floating point would be unacceptable for financial rule normalization.

The current public reference documents `minQty`/`maxQty` in base-asset units, `minNotional`/`maxNotional` in quote-asset units, `tickSize`, `stepSize`, and status values `1` (active) and `0` (inactive). A live public response also exposes side-specific API permissions and online/offline/maintenance timestamps. It additionally includes `maxMarketNotional`, which is not described in that public reference and can contain `-1`; Candela preserves this field's raw numeric representation instead of assigning undocumented semantics.

## Decision

- Add an isolated parser under `candela-ingestion::providers::bingx::spot`. It accepts the complete public response envelope and validates the response code before reading `data.symbols`.
- Preserve provider response order and reject duplicate pair symbols.
- Preserve the provider symbol and derive base/quote ticker components only from the documented `BASE-QUOTE` delimiter. Keep those components as raw provider strings rather than forcing them into canonical `AssetCode` validation: live symbols can contain provider-specific punctuation (for example, `$RIF`). Reject malformed or ambiguous pairs. Do not infer canonical `AssetId` or `InstrumentId` values.
- Parse decimal JSON numbers and decimal strings directly into Candela exact-decimal domain types. Enable `serde_json`'s `arbitrary_precision` feature for this crate so JSON number tokens, including exponent notation, are not rounded through `f64` before conversion.
- Treat `minQty`, `maxQty`, and `stepSize` as base-asset quantities; treat minimum and maximum notional values as quote-asset amounts. Keep price tick independent from quantity step.
- Preserve raw numeric status. Normalize only documented `1` to `Trading` and `0` to `Suspended`; unknown values remain `Unknown` rather than being guessed.
- Preserve optional buy/sell API permission flags and provider online/offline/maintenance timestamps independently from the coarse trading status.
- Preserve the undocumented `maxMarketNotional` field as its raw optional numeric token, including `-1`, until BingX provides a normative definition. Parse the documented `maxNotional` as an exact quote-denominated `Notional`; absent optional metadata remains `None`.
- Keep HTTP transport, authentication, WebSocket feeds, order submission, and canonical identity resolution outside the adapter.

## Consequences

BingX Spot constraints can be normalized without binary floating-point loss, including values expressed in scientific notation. Side-specific API permissions are not collapsed into a single trading-status value, and unknown provider status codes remain diagnosable. The normalizer introduces no new crate dependency; it enables an existing `serde_json` feature locally at the ingestion crate boundary. The parser remains replaceable independently of transport and the other exchange adapters.

## References

- BingX API-owned documentation repository, Spot market reference: <https://github.com/BingX-API/api-ai-skills/blob/main/skills/spot-market/api-reference.md>
- BingX public endpoint: <https://open-api.bingx.com/openApi/spot/v1/common/symbols>
