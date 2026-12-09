# ADR-0055: Bybit Options Canonical Discovery Mapping

- **Status:** Accepted
- **Date:** 2026-12-09
- **Scope:** `candela-ingestion` Bybit Options discovery adapter

## Context

The Bybit Options normalizer produces provider-specific metadata, while the domain market catalog stores canonical assets, instruments, exchange listings and generic versioned trading rules. The two layers need an explicit mapping boundary. Provider symbols and tickers must not create canonical identities automatically.

Bybit's instrument metadata exposes base, quote and settlement coin tickers, option type, expiry, price and quantity filters. The option strike is available only when the symbol uses a recognized format. Bybit Options quantity is expressed in the underlying asset; the product uses European, cash-settled options.

## Decision

Add a separate `providers::bybit::option_discovery` adapter that projects one normalized option into a `DiscoveredInstrument`.

- Resolve base, quote and settlement assets only through explicit `ExchangeAssetReference` bindings in `MarketCatalog`. For this endpoint, the provider coin ticker is the exact reference value available to the adapter. No ticker fallback or automatic asset creation is allowed.
- Require the explicit settlement coin. The currently supported Bybit Options model requires quote and settlement to resolve to the same canonical asset; reject mismatches rather than assuming a payout denomination.
- Require a recognized Call/Put type and normalized strike. Unknown option types and symbols without a recognized strike are not eligible for canonical discovery.
- Build canonical option terms with exact expiry, strike, Call/Put direction, European exercise and cash settlement, according to Bybit's published Options specification.
- Use the explicit settlement asset for margin and settlement, and the quote-denominated payoff model. The canonical contract size is one base-asset unit; listing rules remain denominated in BaseAsset.
- Resolve the complete canonical derivative identity from the existing catalog. If the option has not been explicitly registered, return a typed error. The adapter never allocates an InstrumentId.
- Create the Bybit listing with the exact provider symbol and a derivative product containing the full option terms.
- Project price tick, quantity step, minimum quantity and status into generic versioned trading rules when both price and lot-size filters are present. If either filter is absent, discovery may proceed without a rules snapshot.
- Reject a minimum notional value when the provider metadata does not provide its denomination. Do not silently assign quote or settlement currency.
- Keep exchange-specific maximums and other metadata in the provider-normalized instrument. The generic domain trading-rules model currently stores only its shared minimum/increment/status subset.
- Return a `DiscoveredInstrument` for atomic application through `MarketDiscoveryBatch`. The adapter itself does not mutate the catalog.

## Consequences

Canonical asset and option identity remain explicit, stable and provider-independent. Discovery cannot accidentally merge same-ticker assets or invent a new canonical option. The caller controls rules revision and observation time. Provider-specific constraints not represented by the generic rules model remain available in the normalized Bybit instrument for the exchange integration layer.

## Validation

Fixture-backed adapter tests cover exact asset binding, canonical option lookup, successful atomic listing/rules registration, base-asset quantity denomination, unknown canonical instruments, missing bindings, unknown option types, missing strike/settlement, quote-settlement mismatch, undenominated minimum notional and incomplete filters.

## References

- [Bybit V5 Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument)
- [Introduction to Bybit Options](https://www.bybit.com/en/help-center/article/Introduction-to-Bybit-Options)
- [FAQ — Bybit Options](https://www.bybit.com/en/help-center/article/FAQ-Options-Trading)
