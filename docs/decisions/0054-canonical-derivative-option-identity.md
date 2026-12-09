# ADR-0054: Canonical Derivative Option Identity

- **Status:** Accepted
- **Date:** 2026-12-09
- **Scope:** `candela-domain` canonical derivative identity

## Context

The existing canonical derivative model distinguished perpetuals and dated futures. It could not represent an option's strike, Call/Put direction, exercise convention or cash-versus-physical settlement. Treating an option as a dated future would collapse economically distinct instruments into the same identity key and permit incorrect cross-listing.

The provider-neutral market catalog resolves derivative identities from stable base/quote asset IDs and complete economic terms. Option metadata must therefore participate in that same identity model without embedding exchange-specific symbols or provider types.

## Decision

Extend the domain derivative model with explicit option terms.

- Add `ContractKind::Option` containing `OptionContractTerms`.
- `OptionContractTerms` carries exact UTC expiry, strictly positive `StrikePrice`, `DerivativeOptionType::{Call, Put}`, `OptionExerciseStyle::{European, American, Bermudan}` and `OptionSettlementStyle::{CashSettled, PhysicalDelivery}`.
- Validate strike positivity at the domain boundary. Strike values remain exact `Price` decimals.
- Include the complete option terms in `CanonicalDerivativeTerms`, and therefore in the existing `MarketCatalog` derivative identity key. Call and Put, different strikes, expiries, exercise styles and settlement styles are distinct canonical contracts.
- Preserve the existing `ContractKind::expiry()` and `DerivativeMarket::contract_kind()` reference-based APIs. Perpetuals still have no expiry; dated futures and options expose their exact expiry.
- Keep margin/payoff denomination separate from option direction and exercise style. `MarginModel::Linear` means quote-denominated PnL and is valid for quote-settled options; the option-specific payoff and settlement conventions live in `OptionContractTerms`.
- Keep stable asset IDs, margin asset, settlement asset and canonical contract size in the existing derivative terms. Listing-specific increments and minimums remain in versioned trading rules.
- Do not add provider IDs, symbols, HTTP semantics or new dependencies to the domain crate.

## Consequences

Options can be registered and resolved by complete economic identity. Multiple exchange listings can point to the same canonical option only when their underlying/quote assets, expiry, strike, Call/Put direction, exercise convention, settlement convention, margin/settlement assets and contract size agree. The model remains independent of Bybit's symbol format.

## Validation

Domain tests cover positive strike validation, complete option listing metadata, and catalog identity separation across Call/Put direction, strike, expiry, exercise style and settlement style. Existing futures/perpetual tests continue to validate their prior behavior and API.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Introduction to Bybit Options](https://www.bybit.com/en/help-center/article/Introduction-to-Bybit-Options)
