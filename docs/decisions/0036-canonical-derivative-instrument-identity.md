# ADR-0036: Canonical derivative instrument identity

- Status: Accepted
- Date: 2026-12-08

## Context

Canonical Spot identity is fully described by the ordered pair of stable base and quote `AssetId` values. Derivatives require additional economic terms: perpetual versus dated lifecycle, exact expiry, linear versus inverse payoff denomination model, contract-level reference margin asset, settlement asset, and the amount represented by one contract. Existing exchange listings carry some of these terms using `AssetCode`, which is a provider-facing ticker and cannot safely disambiguate assets across venues.

The existing `OrderQuantityUnit::Contracts` and listing trading rules describe provider-native order quantity semantics. Those listing-specific constraints must remain separate from the canonical identity, while the canonical contract multiplier needs a stable denomination.

## Decision

- Introduce `CanonicalDerivativeTerms` as an explicit, provider-independent description of derivative contract economics.
- Represent the contract-level reference margin asset, settlement asset, and contract-size denomination with stable `AssetId` values, never ticker strings. The reference margin asset is not the account eligible-collateral set.
- Represent one-contract size as a strictly positive exact `Volume` plus its stable denomination through `CanonicalContractSize`.
- Include `ContractKind` (including the exact UTC expiry for dated futures), `MarginModel`, contract-level reference margin asset, settlement asset, and contract size in the derivative identity key.
- Keep base/underlying and quote asset identities on `CanonicalInstrument`; derivative lookup uses those assets together with all canonical derivative terms.
- Require every referenced asset to be registered before a complete derivative instrument can enter the canonical catalog.
- Resolve only exact registered keys. Reject a second `InstrumentId` for an identical key without mutating the catalog; never generate IDs or match provider symbols/tickers.
- Preserve the general `CanonicalInstrument::new` constructor for metadata not yet enriched with derivative terms. Such legacy/incomplete derivative records are not indexed for canonical derivative resolution. Use `new_derivative` for complete identity.
- Keep listing-specific quantity increments, minimums, and provider-native order quantity units in `InstrumentTradingRules`; do not conflate them with canonical contract identity.

## Consequences

- Equivalent listings can share one canonical derivative ID only after their stable assets and full economic terms have been explicitly normalized.
- Contracts that differ by expiry, payoff model, reference margin asset, settlement asset, contract multiplier, or multiplier denomination remain distinct.
- Two assets with the same ticker remain distinguishable because keys use `AssetId`.
- Provider-specific contract aliases and automatic cross-exchange reconciliation remain separate ingestion responsibilities.
- The catalog remains in-memory; persistence and provenance/history for canonical metadata are deferred.
- No new dependency is required; ordered maps and existing exact decimal types are sufficient.

## Validation

Tests cover exact replay, duplicate identity conflicts without mutation, exact lookup, stable-asset validation, ticker collision safety, and distinct perpetual/dated and linear/inverse contracts. Workspace tests, formatting, Clippy, docs, MSRV checks, and diff validation are required before review.

Derivative listing registration currently validates Spot/Derivative classification only. The ingestion/application boundary remains responsible for resolving exchange-scoped asset references and asserting that a listing's normalized terms match its canonical instrument; `AssetCode` equality is not sufficient evidence.
