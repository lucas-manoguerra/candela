# ADR-0076: Derivative margin denomination and account collateral policy

- Status: Accepted
- Date: 2026-12-16
- Issue: #162
- Acceptance review: #179

## Context

`CanonicalDerivativeTerms` currently contains `margin_model`, `margin_asset_id`, `settlement_asset_id`, and a separately denominated `contract_size`. The domain and earlier decisions use the word *margin* for more than one concept: the contract's economic margin denomination, the asset used to collateralize a position, and the collateral assets accepted by an exchange account.

These concepts are related but are not interchangeable:

1. A contract has an economic payoff model and a reference/native margin denomination.
2. A contract has a settlement denomination for realized PnL and settlement flows; this may be independent of its margin asset.
3. An account mode and risk policy determine which assets may collateralize positions, their conversion value/haircuts, and whether cross-collateral is enabled.

Bybit's official Inverse product documentation describes inverse contracts as USD-face-value contracts whose margin and PnL are denominated in the underlying coin. Its UTA documentation separately allows supported collateral assets to contribute USD-equivalent margin balance in Cross Margin and Portfolio Margin modes. Bybit's Order Cost guidance further distinguishes the settlement asset used for fees from other collateral assets that may fund initial margin. The product's underlying denomination therefore does not enumerate every asset an account may pledge.

Bybit's USDT contract documentation describes the corresponding linear product denomination: USDT margin and PnL/settlement, while UTA Cross/Portfolio Margin can use other supported collateral assets. This shows the distinction is not an Inverse-only exception.

Binance COIN-M exchange metadata exposes `baseAsset`, `quoteAsset`, and `marginAsset` as separate fields. The existing Binance COIN-M adapter preserves the provider's explicit margin asset independently from the underlying settlement asset. This is contract/provider metadata and must not be conflated with an account's complete collateral eligibility policy.

## Decision

### 1. Canonical contract terms

Retain the current four independent identity dimensions:

- `margin_model`: the contract payoff denomination model. `Linear` means quote-denominated PnL; `Inverse` means underlying/base-denominated PnL. It does not identify an account margin mode, collateral portfolio, leverage tier, or collateral eligibility policy.
- `margin_asset_id`: the stable canonical identity of the contract's provider-defined/reference margin denomination (the margin asset declared by the product specification or normalized provider contract metadata). It is not a list of assets accepted by a cross-collateral account and must not be changed merely because a user selects another eligible collateral asset.
- `settlement_asset_id`: the stable canonical identity in which the contract settles realized PnL and other contract settlement flows. It remains independent of `margin_asset_id`; fees should be modeled according to their own documented settlement semantics if they can differ.
- `contract_size`: the exact per-contract face value and its denomination. It is independent of both margin and settlement assets.

The term `margin_asset_id` remains in manifest schema v1 and in the current Rust API for compatibility. Its meaning is clarified as the contract-level reference margin asset, not the account's available collateral set. Do not silently reinterpret existing manifest values or change canonical identity keys in this documentation-only decision.

### 2. Account collateral policy is not canonical instrument identity

The following belong to account configuration, exchange risk, or portfolio-margin subsystems, not `CanonicalDerivativeTerms` or the canonical market reference manifest:

- eligible collateral assets and account-specific enablement;
- collateral conversion rates, haircuts, collateral value ratios, and concentration limits;
- isolated/cross/portfolio margin mode and shared-margin grouping;
- balances, borrowing, auto-repayment, liabilities, and available margin;
- leverage, initial/maintenance margin tiers, risk limits, and liquidation rules.

These values may change by account, region, product, risk tier, and time. They must not split an otherwise identical canonical contract into multiple instrument identities. A future account/risk model must represent them explicitly and with their own provenance and temporal validity.

### 3. Provider normalization

Provider adapters must resolve the contract-level margin and settlement assets from explicit provider metadata or authoritative product documentation. They must not infer either asset from the ticker, symbol suffix, `MarginModel`, or a user's account collateral selection.

If a provider exposes only account-specific collateral configuration and does not expose or document a stable contract-level margin denomination, the adapter must fail closed for canonical derivative registration until the required contract semantics are established. It must not substitute an arbitrary eligible collateral asset.

### 4. Examples

| Product | Payoff model | Contract margin asset | Settlement asset | Contract-size denomination | Account collateral qualification |
|---|---|---|---|---|---|
| Bybit BTCUSD Inverse | Inverse | BTC | BTC | USD face value; 1 contract = 1 USD | UTA Cross/Portfolio may use other eligible collateral; this does not change the contract identity. |
| Bybit ETHUSD Inverse | Inverse | ETH | ETH | USD face value; 1 contract = 1 USD | Same account-level qualification as BTCUSD. |
| Bybit BTCUSDT Linear | Linear | USDT | USDT | Base-asset denomination according to the product specification | UTA Cross/Portfolio may use other eligible collateral; this does not change the contract identity. |
| Binance COIN-M contract | Inverse | Explicit provider `marginAsset` | Underlying settlement asset, resolved independently | Explicit provider contract size, normally quote-denominated | Account collateral policy is outside the canonical instrument record. |

The examples describe product-level semantics, not a promise that every account mode, jurisdiction, or currently listed product supports every operation. Current listing metadata and provider documentation must be revalidated before manifest publication.

## Consequences

- The existing canonical identity shape and manifest schema v1 are sufficient for the distinction between contract-level margin denomination and settlement denomination.
- No account collateral list or dynamic haircut data is added to canonical reference data.
- `MarginModel` documentation should consistently describe payoff denomination rather than account margin mode.
- Existing API names (`margin_asset`, `margin_asset_id`) are retained for now, but their documentation must avoid calling the value the complete collateral asset or collateral policy.
- A future API/schema version may consider the more precise name `contract_margin_asset_id`; any rename must be an explicit versioned migration, not a silent field reinterpretation.
- ADR-0058 remains consistent for Bybit Inverse: the underlying is the product's reference margin and settlement denomination, while UTA cross-collateral assets remain account-level.
- ADR-0061 remains consistent for Binance COIN-M: its explicit provider margin asset can be represented independently from inverse PnL settlement.

## Compatibility and migration

This decision does not change serialized fields, enum values, canonical identity keys, constructors, or persisted records. Existing schema v1 manifests retain their current values. Before any manifest is populated, each derivative's margin asset must be reviewed against provider contract metadata/product documentation; no value may be derived from account collateral settings.

If future requirements need to expose accepted collateral assets or margin modes, introduce a separate account/risk model with explicit provider, account scope, effective time, and provenance. Do not extend `CanonicalDerivativeTerms` with a variable list of collateral assets.

## Validation completed before acceptance

- **Bybit Inverse:** current official product documentation confirms underlying-denominated margin, PnL, and settlement for Inverse contracts; UTA Cross/Portfolio may use other eligible collateral assets without changing the contract's PnL settlement denomination.
- **Bybit Linear:** current official product documentation confirms USDT margin and PnL/settlement for USDT contracts; UTA Cross/Portfolio collateral remains an account-level policy.
- **Binance COIN-M:** the current `exchangeInfo` schema exposes `baseAsset`, `quoteAsset`, and `marginAsset` as distinct fields. ADR-0061 and its adapter preserve the provider margin asset independently from underlying settlement.
- **Binance USD-M:** the adapter consumes the explicit provider `marginAsset` and applies its documented, product-specific equality check against quote asset; ADR-0060 explicitly states this is not a universal Linear invariant.
- **OKX:** the public instruments API documents `settleCcy` as the settlement and margin currency for FUTURES/SWAP/OPTION. The adapter's use of that explicit field for both contract dimensions is therefore provider-backed, not inferred from `MarginModel`.
- **BingX COIN-M:** official product guidance identifies the base coin as the principal and settlement denomination for Coin-M contracts. Account margin mode remains separate.
- **Bitunix:** official futures documentation identifies USDT-margined contracts and separately describes Multi-Assets Mode as account-level collateral eligibility.
- **LBank:** its current Linear instruments API exposes `baseCoin` and `quoteCoin`; official USDT-M contract announcements identify the quote-denominated product family. The adapter remains scoped to that documented Linear product semantics and does not model account collateral eligibility.
- Reviewed ADR-0025, ADR-0036, ADR-0054, ADR-0058, ADR-0060, and ADR-0061. Their terminology is consistent with this decision: payoff denomination, contract reference margin asset, settlement asset, and contract-size denomination remain distinct.
- Audited `DerivativeMarket`, `CanonicalDerivativeTerms`, the manifest loader, and current call sites. No account/risk subsystem consumes `margin_asset_id` as an eligible-collateral list or account-selected asset.
- Confirmed `crates/candela-app/reference-data/manifest.v1.json` remains schema v1 with empty `assets`, `exchange_asset_bindings`, and `instruments` arrays. No identity was published and no discovery was enabled.
- No serialized field, enum value, constructor, canonical identity key, runtime behavior, or public API was changed by this decision.

## References

- [Bybit - Introduction to Inverse Perpetual and Expiry Contracts](https://www.bybit.com/en/help-center/article/Introduction-to-Inverse-Contract)
- [Bybit - Order Cost (Perpetual and Expiry Contracts)](https://www.bybit.com/en/help-center/article/Order-Cost-USDT-Contract)
- [Bybit - Introduction to USDT Perpetual and Expiry Contracts](https://www.bybit.com/en/help-center/article/Introduction-to-USDT-Perpetual-Expiry-Contract)
- [Bybit - Initial Margin (Inverse Perpetual and Expiry Contracts)](https://www.bybit.com/help-center/article/Initial-Margin-Inverse-Contract)
- [Binance - COIN-M Exchange Information](https://developers.binance.com/docs/derivatives/coin-margined-futures/market-data/rest-api/Exchange-Information)
- [OKX - API v5 Get Instruments](https://www.okx.com/docs-v5/en/#public-data-rest-api-get-instruments)
- [BingX - Coin-Margined / Inverse Contract FAQ](https://bingx.com/en/support/articles/11263261657743)
- [Bitunix - Futures Introduction to Combined Margin](https://www.bitunix.com/hub/helpcenter/article/bitunix-futures-introduction-to-combined-margin?id=80)
- [LBank - USDT-Margined Perpetual Contract announcement](https://www.lbank.com/support/articles/40492142866201)
- [LBank - Get Trading Product Information](https://www.lbank.com/apidocs/api-reference/market-data/get-instruments/)
- [ADR-0025: Exchange and derivative market taxonomy](0025-exchange-and-derivative-market-taxonomy.md)
- [ADR-0036: Canonical derivative instrument identity](0036-canonical-derivative-instrument-identity.md)
- [ADR-0054: Canonical derivative option identity](0054-canonical-derivative-option-identity.md)
- [ADR-0058: Bybit Inverse canonical discovery adapter](0058-bybit-inverse-canonical-discovery-adapter.md)
- [ADR-0060: Binance USD-M canonical discovery adapter](0060-binance-usdm-canonical-discovery-adapter.md)
- [ADR-0061: Binance COIN-M canonical discovery adapter](0061-binance-coinm-canonical-discovery-adapter.md)
