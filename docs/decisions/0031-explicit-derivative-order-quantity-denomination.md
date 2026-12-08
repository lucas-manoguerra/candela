# ADR-0031: Explicit derivative order-quantity denomination

- Status: Accepted
- Date: 2026-12-08

## Context

Exchange APIs do not use one universal unit for derivative order quantities. For example, OKX documents `lotSz` and `minSz` as contract counts for derivatives but base-currency quantities for Spot. Binance COIN-M instrument metadata separately exposes `contractSize`, while its price/quantity precision fields are explicitly not substitutes for actual tick and step filters. A single unqualified decimal `qtyStep` therefore cannot be interpreted safely across all listings.

The current trading-rules snapshot stores exact quantity increments and minimums but does not identify their unit. That ambiguity can cause incorrect order validation and incorrect conversion between contracts and underlying exposure.

## Decision

- Add `OrderQuantityUnit` to every `InstrumentTradingRules` snapshot.
- `BaseAsset` means the exchange expresses order quantity in the canonical instrument's base asset.
- `Contracts` means quantity is a count of derivative contracts and carries an explicit `ContractSize`.
- `ContractSize` is a strictly positive exact amount plus its `AssetCode` denomination. This represents both base-asset multipliers (e.g. a fraction of BTC per contract) and quote-denominated inverse face values (e.g. USD per contract) without assuming one model.
- Quantity increment and optional minimum quantity are expressed in the snapshot's declared `OrderQuantityUnit`; they are never silently converted by the domain constructor.
- Spot listings must use `BaseAsset`. Derivative listings may use either `BaseAsset` or `Contracts`, according to the provider's documented order-quantity semantics.
- Preserve exact decimal arithmetic and do not infer quantity units from symbols, margin model, exchange name, precision fields, or ticker text.
- Do not introduce a provider SDK or transport dependency. Provider adapters are responsible for mapping documented exchange metadata into this explicit domain type.

## Consequences

- Order validation can interpret quantity increments and minimums without guessing whether values represent base-asset units or contract counts.
- Contract size is explicit and asset-denominated, enabling later risk and exposure calculations to use the correct conversion basis.
- Existing rules snapshots must now supply a quantity unit; this is an intentional API tightening before any provider adapter or order-entry implementation exists.
- The domain does not calculate contract exposure or round quantities. Those operations belong in separately tested financial calculations and order validation.

## Evidence

- OKX API documentation states that `lotSz` and `minSz` are contract counts for derivatives and base-currency quantities for Spot: https://my.okx.com/docs-v5/en/.
- Binance COIN-M exchange information exposes `contractSize` and separately documents that `pricePrecision` and `quantityPrecision` must not be used as `tickSize` and `stepSize`: https://developers.binance.com/docs/derivatives/coin-margined-futures/market-data/rest-api/Get-Funding-Info.

## Validation

Tests cover positive exact contract size, explicit quote-denominated inverse contract size, base-asset quantities, and rejection of contract-denominated Spot rules. Workspace tests, formatting, Clippy, and documentation builds are required before review.
