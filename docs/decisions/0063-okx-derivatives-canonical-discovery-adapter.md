# ADR-0063: OKX Derivatives Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

OKX API v5 exposes SWAP and FUTURES metadata with a documented underlying pair, settlement currency, linear/inverse contract type, contract face value and denomination, optional contract multiplier, exact lifecycle, and contract-count trading filters.

The existing normalizer preserves raw provider fields and normalizes recognized payoff models and lifecycle. Canonical derivative identity requires stable base/quote asset identities, settlement identity, payoff model, contract denomination, and exact expiry.

The domain contract-size model currently represents one exact face value and denomination but does not retain a separate non-unit OKX ctMult factor.

## Decision

Add a provider-specific adapter that:

- Parses the documented underlying value as exactly one BASE-QUOTE pair. The resulting codes are used only for exchange-scoped asset lookup; both assets still require explicit OKX bindings. It never derives identity from instId or creates canonical IDs.
- Resolves the explicit settleCcy and ctValCcy through OKX asset-reference bindings.
- Requires linear contracts to settle in the canonical quote asset and have ctValCcy resolve to the canonical base asset.
- Requires inverse contracts to settle in the canonical base asset and have ctValCcy resolve to the canonical quote asset.
- Rejects unknown ctType values and any mismatch between the normalized contract value denomination and the payoff model.
- Supports absent ctMult or a numeric multiplier equal to one. Non-unit multipliers fail closed until the canonical derivative terms can represent ctMult independently; the normalized provider model continues to preserve the exact original multiplier.
- Resolves the canonical derivative only through registered base/quote AssetIds and complete CanonicalDerivativeTerms. The settlement currency is used for both margin and settlement, matching OKX's documented field semantics.
- Uses the normalized perpetual or dated-future lifecycle, including X-Perp perpetual classification and exact expiry instants.
- Preserves the exact provider instId in the listing.
- Preserves contract-count quantities using OrderQuantityUnit::Contracts with the exact ctVal amount and denomination. Trading rules include tick size, lot step, minimum contract count, and normalized provider status.
- Does not project provider-specific maximum order quantities into generic rules.
- Returns a discovery record; atomic application remains the responsibility of MarketDiscoveryBatch.

## Consequences

OKX linear and inverse derivatives can resolve to canonical identities without confusing contract counts with base-asset volume or losing settlement denomination. Swaps, dated futures, and X-Perp products retain their lifecycle semantics. Unknown models, unsupported multipliers, missing bindings, and inconsistent settlement/face-value denominations fail explicitly. Provider-specific maximums and multiplier metadata remain available to downstream adapters.

## References

- [OKX API v5: Get instruments](https://www.okx.com/docs-v5/en/#public-data-rest-api-get-instruments)
- [OKX API v5: Instrument fields and contract specifications](https://www.okx.com/docs-v5/en/)
- [ADR-0040: OKX SWAP and FUTURES Metadata Normalization](0040-okx-derivatives-metadata-normalization.md)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
- [ADR-0031: Explicit Derivative Order Quantity Denomination](0031-explicit-derivative-order-quantity-denomination.md)
