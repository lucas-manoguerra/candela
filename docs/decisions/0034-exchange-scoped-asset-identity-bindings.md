# ADR-0034: Explicit exchange-scoped asset identity bindings

- Status: Accepted
- Date: 2026-12-08

## Context

`AssetId` is the stable canonical identity in Candela, while exchange adapters discover provider-facing asset references such as asset codes or native identifiers. These values are not globally unique: equal tickers may represent different assets, and one canonical asset may have different references on different exchanges. The Binance Spot `exchangeInfo` response supplies asset codes but does not supply Candela canonical IDs.

The market discovery coordinator intentionally accepts already-resolved canonical assets and instruments. Automatically deriving canonical IDs from symbols or ticker strings would silently conflate unrelated assets and make identity unstable.

## Decision

- Add `ExchangeAssetReference`, an opaque, exact reference scoped by `Exchange`.
- Require adapters to preserve sufficient disambiguating context in the opaque reference when the source exposes it (for example, a network or provider-native asset identifier). The domain does not parse or normalize provider-specific reference formats.
- Add explicit reference bindings to `MarketCatalog`, mapping one exchange-scoped reference to one registered `AssetId`.
- Require the canonical asset to be registered before binding.
- Make exact replay idempotent and reject attempts to rebind an existing reference to a different asset.
- Expose exact lookup only. Do not infer equivalence from ticker equality, display names, fuzzy matching, or cross-exchange coincidence.
- Keep instrument identity resolution separate: a resolved asset pair and product still require an explicit canonical `InstrumentId` before constructing a `DiscoveredInstrument`.

## Consequences

- Provider adapters can resolve exchange-specific asset references through an explicit, deterministic domain mapping without owning canonical identity policy.
- Multiple exchange references can map to one canonical asset, while identical reference strings on different exchanges remain distinct.
- Ambiguous or unknown references remain unresolved until explicitly curated; no speculative mapping is created.
- The mapping is currently in-memory and has no provenance, revision history, persistence, or automatic reconciliation. Those concerns require a separate design before production reference-data synchronization.
- No new dependencies are required.

## Validation

Tests cover exchange scoping, explicit target registration, exact replay idempotency, conflicting rebind rejection without mutation, and preservation of separate assets that share a ticker.
