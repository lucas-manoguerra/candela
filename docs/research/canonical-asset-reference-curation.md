# Canonical asset reference curation — initial evidence review

- **Status:** Preliminary research; no manifest records approved for publication.
- **Reviewed:** 2026-12-16.
- **Scope:** First bounded candidate set for the existing Bybit Inverse discovery adapter.
- **Related decisions:** ADR-0028, ADR-0034, ADR-0058, ADR-0075.
- **Manifest:** `crates/candela-app/reference-data/manifest.v1.json` remains intentionally empty.

## Purpose and publication rule

This review evaluates whether a small initial set of canonical asset identities and Bybit references can be supported by primary evidence. It does not publish IDs, bindings, or instruments. The current domain model deliberately separates canonical identity from provider codes, and the manifest is a reviewed source of truth rather than a cache of exchange metadata.

A candidate is publishable only when the evidence identifies the represented asset, the exact provider reference consumed by the adapter, and the scope in which that reference has the claimed meaning. A provider instrument response proves the provider's own product metadata; it does not independently prove cross-provider asset equivalence. Matching tickers are never sufficient.

## Relevant implementation constraints

- `AssetId` is opaque and independent of `AssetCode` and display name. ADR-0028 explicitly notes that ticker equality does not establish identity and that chain/network-specific token identity is not represented by the current domain `Asset` fields.
- `ExchangeAssetReference` is exact and exchange-scoped. The current Bybit inverse adapter resolves the provider's base, quote, and settlement codes by constructing `ExchangeAssetReference::new(Exchange::Bybit, code)`; the manifest binding reference must therefore be the exact code emitted by the normalizer, not a symbol or a guessed alias.
- ADR-0058 requires the inverse settlement asset to resolve to the same canonical asset as the base/underlying asset. The quote asset is separate and is used as the denomination for the one-USD contract size.
- Bybit's public instrument endpoint exposes `baseCoin`, `quoteCoin`, and `settleCoin`; its coin-information endpoint separately exposes coin and chain metadata, including chain and contract-address fields. These are different evidence scopes and must not be conflated.
- The current manifest schema records `id`, `code`, `display_name`, and provenance for an asset, plus exact exchange/reference bindings. It has no structured asset-class or network field. Network-sensitive distinctions must therefore be represented by separate opaque IDs and explicitly scoped bindings; if the exact provider reference cannot express the distinction, do not publish the binding.

## Candidate assessment

| Candidate | Primary identity evidence | Bybit evidence | Preliminary disposition |
|---|---|---|---|
| Native Bitcoin (BTC) | Bitcoin.org describes Bitcoin as a decentralized peer-to-peer payment network and identifies BTC as the common unit of the Bitcoin currency. | Bybit's Inverse FAQ identifies BTC as the underlying for BTCUSD and states that margin, fees, and P&L settle in BTC. The V5 instrument endpoint exposes the base and settlement coin fields. | Strong candidate for the **Bybit Inverse market-code namespace**. Not yet approved as a general Bybit wallet/deposit binding until the current coin/chain response is reviewed. |
| Native Ether (ETH) | Ethereum.org identifies ether (ETH) as Ethereum's native cryptocurrency and distinguishes native ETH from wrapped ETH representations. | Bybit's Inverse FAQ identifies ETH inverse products and states that the underlying asset is used for margin and settlement. The V5 instrument endpoint exposes the base and settlement coin fields. | Strong candidate for the **Bybit Inverse market-code namespace**. Not yet approved as a general Bybit wallet/deposit binding until the current coin/chain response is reviewed. |
| United States dollar (USD) | ISO 4217 defines internationally recognized currency codes and explicitly identifies USD as the US dollar code. | Bybit's Inverse FAQ uses XXXUSD naming for inverse contracts; the V5 instrument schema exposes `quoteCoin`. Existing adapter tests and implementation resolve `USD` through the Bybit exchange-scoped reference path. | Candidate as the inverse contract's **quote/contract-denomination asset**, not as a crypto token or transferable Bybit coin. Confirm live instrument metadata before publication. |
| Tether USD (USDT) | Not assessed in this bounded inverse-market review. | USDT is not the quote denomination in the Bybit Inverse contract model covered by ADR-0058. | Excluded from this initial candidate set. Do not equate USDT with USD. A future review must evaluate issuer evidence and each relevant network/contract representation independently. |
| Wrapped/bridged BTC or ETH representations | Ethereum.org explicitly distinguishes wrapped ETH from native ETH; equivalent distinctions apply to other wrapped/bridged representations and require contract-level evidence. | Bybit's asset API exposes chain metadata and contract-address fields, but this review has not verified live records for every relevant chain. | Excluded. Never bind a wrapped or bridged representation to the native asset solely because its ticker or redemption claim matches. |

## Exact provider-reference semantics

The Bybit inverse adapter currently consumes provider coin-code strings for all three asset roles:

- `baseCoin` → canonical underlying/base asset.
- `quoteCoin` → canonical quote and contract-size denomination asset.
- `settleCoin` → canonical settlement asset, which ADR-0058 requires to equal the resolved base asset.

The current Bybit API documentation defines the market endpoint fields and a separate coin-information endpoint. The latter reports a coin code and an array of chain records, including chain identifiers and contract addresses. This means the string `BTC` or `ETH` in market metadata must not automatically be treated as proof of one deposit/withdrawal network. The adapter's current reference type has no separate market-vs-wallet namespace and no chain dimension. The safe initial interpretation is therefore limited to the market metadata semantics used by the Inverse adapter; broader wallet/spot reuse requires an explicit design review.

The `USD` reference is a quote/denomination code, not evidence that Bybit exposes a transferable USD crypto balance. It must only be bound to the canonical fiat currency identity if the live Inverse metadata confirms that exact code. It must never be confused with USDT, USDC, or a tokenized dollar representation.

## Current Bybit Inverse market observation

A live read-only query of the public V5 endpoint was performed on 2026-12-16. Requests used `GET https://api.bybit.com/v5/market/instruments-info?category=inverse&symbol=<symbol>`. Both responses returned `retCode: 0`, `retMsg: OK`, and `result.category: inverse`.

| Requested symbol | API response time (UTC) | `contractType` | `status` | `baseCoin` | `quoteCoin` | `settleCoin` |
|---|---|---|---|---|---|---|
| `BTCUSD` | `2026-12-16T21:02:59.031Z` | `InversePerpetual` | `Trading` | `BTC` | `USD` | `BTC` |
| `ETHUSD` | `2026-12-16T21:02:59.505Z` | `InversePerpetual` | `Trading` | `ETH` | `USD` | `ETH` |

The requests were made at `2026-12-16T21:03:01Z` UTC. This is a point-in-time observation of Bybit's **market instrument namespace**, not a durable listing guarantee and not evidence of deposit/withdrawal network identity. It confirms that the current inverse market metadata emits the exact provider references `BTC`, `ETH`, and `USD` for these two instruments. The observed `priceFilter` and `lotSizeFilter` values are market-rule metadata and do not establish canonical asset identity; they are intentionally not copied into the reference manifest.

The separate V5 Get Coin Info endpoint documents `coin` plus per-chain `chain`, `chainType`, and `contractAddress` fields. Its official request examples use signed API credentials. No authenticated live BTC/ETH coin-info response was reviewed in this investigation; consequently no wallet/network binding is approved. A current authenticated response must be reviewed independently before any such binding is considered.

## Inverse derivative terms — separate evidence

The current public instrument response identifies both observed products as `InversePerpetual`, but the V5 instrument response schema does not expose a `contractSize` field. Bybit's separate Order Cost documentation explicitly states that inverse order quantity is denominated in USD and that **1 contract = 1 USD**. The same documentation says inverse contracts settle in their respective underlying coin; its UTA note distinguishes collateral from settlement: other eligible collateral assets may fund initial margin, while opening/closing fees remain payable in the respective settlement asset.

| Candidate | Product kind | Quantity / contract size | Settlement denomination | Account-margin qualification |
|---|---|---|---|---|
| BTCUSD | Inverse perpetual | 1 contract = 1 USD | BTC | Underlying-denominated inverse model; UTA may use other eligible collateral for initial margin. |
| ETHUSD | Inverse perpetual | 1 contract = 1 USD | ETH | Underlying-denominated inverse model; UTA may use other eligible collateral for initial margin. |

This supports a candidate manifest `contract_size` of exact amount `1` denominated by the canonical USD asset, and an inverse settlement asset equal to the canonical underlying. It does **not** by itself settle how the current single `margin_asset_id` field should describe an inverse contract when UTA permits alternative collateral assets. The static derivative term must not be confused with an account's collateral policy. ADR-0058 currently describes underlying-denominated margin; reconcile that vocabulary with the current UTA behavior before publishing canonical derivative records. No instrument IDs or manifest records are approved by this research.

## Evidence register

| Source | Claim supported | Limits |
|---|---|---|
| [Bitcoin.org — FAQ](https://bitcoin.org/en/faq) and [Bitcoin.org — vocabulary](https://bitcoin.org/en/vocabulary) | Bitcoin is a decentralized peer-to-peer network/currency; BTC is the common unit code. | Does not identify Bybit's internal asset-code semantics or prove any exchange binding. |
| [Ethereum.org — What is Ether?](https://ethereum.org/what-is-ether/) | ETH is Ethereum's native cryptocurrency; wrapped ETH is a distinct tokenized representation. | Does not identify Bybit's internal asset-code semantics or prove any exchange binding. |
| [ISO — ISO 4217 currency codes](https://www.iso.org/iso-4217-currency-codes.html) | ISO 4217 provides standardized currency codes and explicitly maps USD to the US dollar. | Currency code evidence does not prove that an exchange instrument uses USD in a particular product; provider metadata must confirm it. |
| [Bybit — Get Instruments Info](https://bybit-exchange.github.io/docs/v5/market/instrument) | Official market metadata contract, including category, symbol, baseCoin, quoteCoin, settleCoin, status, and cursor behavior. | Provider product metadata only; not proof of cross-exchange asset identity. |
| [Bybit — Get Coin Info](https://bybit-exchange.github.io/docs/v5/asset/coin-info) | Official coin/chain metadata shape, including `coin`, `chain`, `chainType`, and `contractAddress`. | Documentation of response shape is not a reviewed live response for BTC/ETH and does not prove a universal network mapping. |
| [Bybit — Inverse Contract FAQ](https://www.bybit.com/en/help-center/article/Inverse-Contract-FAQ) | BTCUSD/ETHUSD underlying naming and underlying-denominated inverse margin, fees, and P&L; UTA collateral exceptions are described separately in the Order Cost article. | Does not establish a Bybit wallet-chain mapping or a cross-exchange identity by itself. |
| [Bybit — Introduction to Inverse Perpetual and Expiry Contracts](https://www.bybit.com/en/help-center/article/Introduction-to-Inverse-Contract) | Inverse contract value is USD-denominated and settled in the underlying; product-level contract semantics. | Does not establish current listings or the current live coin-code set. |
| [Bybit — Order Cost (Perpetual and Expiry Contracts)](https://www.bybit.com/en/help-center/article/Order-Cost-USDT-Contract) | Inverse quantity is denominated in USD; 1 contract equals 1 USD; inverse settlement/fees use the respective coin, with UTA collateral behavior explicitly distinguished. | Does not provide canonical asset IDs or prove the provider reference bindings; account collateral policy is not identical to the static derivative margin denomination. |

## Publication blockers and required follow-up

1. The current public Bybit V5 Inverse instrument responses for `BTCUSD` and `ETHUSD` are now recorded above, including server timestamps and exact `baseCoin`, `quoteCoin`, and `settleCoin` values. Revalidate them at publication time and verify the adapter-normalized representation against the captured fields.
2. Retrieve and review the current Bybit coin-information records for BTC and ETH, including every returned chain and contract address. Determine whether the provider's market coin code represents one internal asset across those networks or whether a market-code-to-wallet-asset distinction is needed.
3. The live instrument response confirms `quoteCoin: USD` for the two observed contracts. Before publication, validate the canonical fiat identity and retain ISO 4217 provenance; never infer USD from a symbol suffix or equate it with USDT, USDC, or a tokenized dollar.
4. Review whether the current `ExchangeAssetReference` can safely represent the required scope. If a reference must distinguish market-account units from network-specific deposit/withdrawal assets, design that distinction explicitly before adding bindings; do not smuggle it into an undocumented string convention.
5. Assign opaque stable IDs only after the evidence and scope are approved. Record a rationale, RFC 3339 review timestamp, and direct source URLs on each asset and binding record.
6. The official Order Cost documentation now supports `1 USD` per inverse contract for BTCUSD/ETHUSD and underlying settlement. Before publishing derivative records, reconcile ADR-0058 and the manifest `margin_asset_id` semantics with UTA alternative-collateral behavior; do not conflate static contract denomination with account collateral policy.

## Recommendation

Do **not** modify the manifest in this issue. BTC, ETH, and USD are credible candidates for a narrowly scoped Bybit Inverse reference set, and the live market-instrument fields have now been reviewed. Bybit coin/chain records and the distinction between static derivative margin denomination and UTA collateral policy remain unresolved. USDT and wrapped/bridged assets remain explicitly outside this candidate set. Keep the embedded manifest empty and discovery disabled until the publication blockers above are resolved and the resulting IDs, bindings, and derivative terms receive review.

## References

- [ADR-0028 — Canonical asset and instrument metadata](../decisions/0028-canonical-asset-and-instrument-metadata.md)
- [ADR-0034 — Explicit exchange-scoped asset identity bindings](../decisions/0034-exchange-scoped-asset-identity-bindings.md)
- [ADR-0058 — Bybit Inverse canonical discovery adapter](../decisions/0058-bybit-inverse-canonical-discovery-adapter.md)
- [ADR-0075 — Application ownership and bootstrap of canonical market reference data](../decisions/0075-market-catalog-ownership-and-reference-data-bootstrap.md)
- [Canonical market reference manifest v1](../specifications/canonical-market-reference-manifest-v1.md)
