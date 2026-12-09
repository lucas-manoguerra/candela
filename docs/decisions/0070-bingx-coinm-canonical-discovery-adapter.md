# ADR-0070: BingX Coin-M Canonical Discovery Adapter

- Status: Accepted
- Date: 2026-12-09

## Context

BingX Coin-M (CSwap) exposes inverse perpetual contracts with `BASE-USD` symbols. The normalized contracts endpoint provides price precision, minimum contract value in USD, minimum trade value in USD, minimum order quantity in contracts, status, and listing time. It does not expose the face value represented by one contract.

The face value is symbol-specific. BingX's official product guidance lists BTCUSD at 100 USD per contract and ETHUSD at 10 USD per contract; the live BTC-USD product page also displays a 100 USD contract face value. Therefore neither a universal one-dollar multiplier nor a value inferred from `minTickSize` or `minTradeValue` is safe.

BingX documents Coin-M margin and PnL settlement in the underlying cryptocurrency. The API's `pricePrecision` is a decimal-place count, not an exact price tick.

## Decision

Add a provider-specific discovery adapter that:

- Resolves base, USD quote, and settlement assets only through explicit BingX `ExchangeAssetReference` bindings.
- Verifies that the settlement asset resolves to the same canonical asset as the underlying/base asset.
- Requires the caller to supply the exact positive USD face value represented by one contract as a `Volume` argument. The caller is responsible for sourcing this value from a verified, symbol-specific BingX contract specification.
- Denominates `CanonicalContractSize` in the canonical USD quote asset and uses `MarginModel::Inverse`, with base-asset margin and settlement.
- Resolves only a pre-registered canonical inverse perpetual identity whose complete terms include the exact supplied contract face value.
- Preserves the exact provider symbol in the derivative listing.
- Does not create generic trading rules. `pricePrecision` is not a price tick, and the endpoint does not provide a quantity step. `minQty` and the USD minimum-value fields remain in normalized provider metadata.
- Returns a discovery record; atomic application remains the responsibility of `MarketDiscoveryBatch`.

## Consequences

BingX Coin-M contracts can be associated with canonical inverse perpetual identities without assuming that all symbols share the same face value. Missing or incorrect caller-supplied values fail closed because they cannot resolve the already-registered canonical identity. The adapter does not fabricate trading increments.

The additional argument is intentional: the current public contracts endpoint is insufficient to derive the per-contract face value. A future provider endpoint that supplies the face value can be normalized and used to remove this caller-supplied input in a separate, evidence-backed change.

## References

- [BingX API: Coin-M contract information endpoint](https://github.com/BingX-API/api-ai-skills/blob/main/skills/cswap-market/api-reference.md)
- [BingX: Introducing Coin-M Perpetual Futures](https://bingx.com/en/support/articles/11263343659535/)
- [BingX: BTC-USD Coin-M product page](https://bingx.com/en/perpetual/BTC-USD)
- [ADR-0043: BingX Coin-M Contract Metadata Normalization](0043-bingx-coinm-contract-metadata-normalization.md)
- [ADR-0036: Canonical Derivative Instrument Identity](0036-canonical-derivative-instrument-identity.md)
