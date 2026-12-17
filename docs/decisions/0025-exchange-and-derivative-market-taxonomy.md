# ADR-0025: Exchange and derivative market taxonomy

- Status: Accepted
- Date: 2026-12-08

## Context

Candela's initial market-data provider set is Binance, OKX, BingX, LBank, Bitunix, and Bybit. Their public APIs use different product labels and category boundaries. Treating `Futures` and `USD-M` as mutually exclusive market types would lose information: USD-M is a provider product-family label, while perpetual and dated futures describe contract lifecycle. The provider label does not replace the domain's explicit payoff model, contract-level reference margin asset, or settlement asset. Some providers expose linear and inverse contracts under different API categories.

Provider API names, instrument symbols, and market-product semantics must not leak into the core domain. The model must preserve enough information to distinguish spot from derivatives and to identify a derivative's lifecycle, payoff denomination model, contract-level reference margin asset, and settlement asset, separately from account collateral policy.

## Decision

- Represent the initial supported venues with the domain `Exchange` enum: Binance, OKX, BingX, LBank, Bitunix, and Bybit. Stable lowercase Candela identifiers are not provider API symbols.
- Represent the product class as `MarketProduct::Spot` or `MarketProduct::Derivative`.
- A derivative explicitly carries `ContractKind` (`Perpetual` or `DatedFuture` with an exact UTC expiry instant), `MarginModel` (`Linear` or `Inverse`) as its payoff denomination model, the contract-level reference `margin_asset`, and `settlement_asset`. Account collateral eligibility is separate.
- Normalize a USD-M product as a linear derivative only where its product semantics establish quote-denominated PnL. Resolve the contract-level reference margin asset and settlement asset independently from explicit provider metadata or authoritative product documentation (they may coincide, commonly as USDT or USDC); do not encode `USD-M` as a separate product class or infer account collateral eligibility. Coin-margined/inverse contracts remain representable without special-case provider enums.
- Keep provider-native category names, symbol formatting, instrument metadata discovery, and alias mapping inside provider adapters. `AssetCode` is a canonical ASCII ticker; adapters must explicitly normalize aliases before constructing it.
- Do not infer contract properties from a symbol or exchange name. Missing/unknown provider metadata must remain unresolved at the adapter boundary rather than be guessed.
- This taxonomy is independent of transport, authentication, account configuration, and order-entry capabilities.

## Consequences

- One domain model can represent the selected exchanges without making their API taxonomies part of the domain.
- Product kind, contract lifecycle, payoff model, reference margin denomination, and settlement are independently queryable and testable.
- Adding another exchange requires extending the curated `Exchange` set and its adapter; it does not require changing derivative semantics.
- This ADR does not yet define canonical instrument identity, market-data subscriptions, or provider-specific instrument discovery.
