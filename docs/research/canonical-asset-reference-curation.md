# Canonical asset reference curation — initial evidence review

- **Status:** Initial Bybit Inverse market-only reference set published in manifest v1.
- **Reviewed:** 2026-12-17.
- **Scope:** Initial published market-only reference set for the existing Bybit Inverse discovery adapter.
- **Related decisions:** ADR-0028, ADR-0034, ADR-0058, ADR-0075, ADR-0076 (Accepted).
- **Manifest:** `crates/candela-app/reference-data/manifest.v1.json` contains three assets, three Bybit market-code bindings, and two inverse perpetual instruments.

## Purpose and publication rule

This review records the evidence and scope for the initial published set of canonical asset identities and Bybit market references. The manifest publishes explicit IDs, bindings, and instrument identities as reviewed source data; it is not a cache of exchange metadata. The current domain model deliberately separates canonical identity from provider codes.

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
| Native Bitcoin (BTC) | Bitcoin.org describes Bitcoin as a decentralized peer-to-peer payment network and identifies BTC as the common unit of the Bitcoin currency. | Bybit's Inverse FAQ identifies BTC as the underlying for BTCUSD and states that margin, fees, and P&L settle in BTC. The V5 instrument endpoint exposes the base and settlement coin fields. | Approved for the **Bybit Inverse market-code namespace**. Not yet approved as a general Bybit wallet/deposit binding until the current coin/chain response is reviewed. |
| Native Ether (ETH) | Ethereum.org identifies ether (ETH) as Ethereum's native cryptocurrency and distinguishes native ETH from wrapped ETH representations. | Bybit's Inverse FAQ identifies ETH inverse products and states that the underlying asset is used for margin and settlement. The V5 instrument endpoint exposes the base and settlement coin fields. | Approved for the **Bybit Inverse market-code namespace**. Not yet approved as a general Bybit wallet/deposit binding until the current coin/chain response is reviewed. |
| United States dollar (USD) | ISO 4217 defines internationally recognized currency codes and explicitly identifies USD as the US dollar code. | Bybit's Inverse FAQ uses XXXUSD naming for inverse contracts; the V5 instrument schema exposes `quoteCoin`. Existing adapter tests and implementation resolve `USD` through the Bybit exchange-scoped reference path. | Approved as the inverse contract's **quote/contract-denomination asset**, not as a crypto token or transferable Bybit coin. The pre-publication live observation confirmed this role for both instruments. |
| Tether USD (USDT) | Not assessed in this bounded inverse-market review. | USDT is not the quote denomination in the Bybit Inverse contract model covered by ADR-0058. | Excluded from this initial candidate set. Do not equate USDT with USD. A future review must evaluate issuer evidence and each relevant network/contract representation independently. |
| Wrapped/bridged BTC or ETH representations | Ethereum.org explicitly distinguishes wrapped ETH from native ETH; equivalent distinctions apply to other wrapped/bridged representations and require contract-level evidence. | Bybit's asset API exposes chain metadata and contract-address fields, but this review has not verified live records for every relevant chain. | Excluded. Never bind a wrapped or bridged representation to the native asset solely because its ticker or redemption claim matches. |

## Exact provider-reference semantics

The Bybit inverse adapter currently consumes provider coin-code strings for all three asset roles:

- `baseCoin` → canonical underlying/base asset.
- `quoteCoin` → canonical quote and contract-size denomination asset.
- `settleCoin` → canonical settlement asset, which ADR-0058 requires to equal the resolved base asset.

The current Bybit API documentation defines the market endpoint fields and a separate coin-information endpoint. The latter reports a coin code and an array of chain records, including chain identifiers and contract addresses. This means the string `BTC` or `ETH` in market metadata must not automatically be treated as proof of one deposit/withdrawal network. The adapter's current reference type has no separate market-vs-wallet namespace and no chain dimension. The safe initial interpretation is therefore limited to the market metadata semantics used by the Inverse adapter; broader wallet/spot reuse requires an explicit design review.

The `USD` reference is a quote/denomination code, not evidence that Bybit exposes a transferable USD crypto balance. It must only be bound to the canonical fiat currency identity if the live Inverse metadata confirms that exact code. It must never be confused with USDT, USDC, or a tokenized dollar representation.

## Market namespace versus wallet/network identity

The current domain model deliberately describes an **economic asset unit**, not every token or deposit representation that may exist on a blockchain network:

- `Asset` has an opaque stable `AssetId`, canonical code, and display name. ADR-0028 explicitly defers chain/network-specific token identity to a future extension. A canonical Bitcoin or Ether asset in this model therefore denotes the economic unit used by a market contract; it does not identify a particular deposit token or chain representation.
- `ExchangeAssetReference` is an exact opaque value scoped by `Exchange`. Its implementation does not parse a network suffix or impose a reference grammar. ADR-0034 requires adapters to include disambiguating context **when the source exposes it**; it does not require inventing a network dimension absent from the market source.
- The Bybit Inverse instruments-info endpoint exposes `baseCoin`, `quoteCoin`, and `settleCoin` in the Bybit **market-instrument namespace**. The adapter consumes those exact values to resolve the contract's base, quote, and settlement units. For this adapter only, `Bybit:BTC`, `Bybit:ETH`, and `Bybit:USD` mean the corresponding Bybit market metadata codes. They are not wallet, deposit, withdrawal, or chain references.

Consequently, the lack of an authenticated Get Coin Info response does **not** by itself block a market-namespace binding. Get Coin Info's `coin` and per-chain `chain`/`chainType`/`contractAddress` records belong to a different wallet/asset-transfer evidence scope. They would be required before making any claim about deposit/withdrawal representations or binding a particular network token. No such wallet/network binding is proposed here.

The source evidence and the pre-publication read-only instruments-info check support the following published **market-namespace bindings**:

| Exact Bybit market reference | Proposed economic unit | Supported role in the reviewed inverse instruments | Scope decision |
|---|---|---|---|
| `BTC` | Native Bitcoin (BTC) | `baseCoin` and `settleCoin` for BTCUSD | Candidate for Bybit Inverse market metadata only; not a wallet/network identity. |
| `ETH` | Native Ether (ETH) | `baseCoin` and `settleCoin` for ETHUSD | Candidate for Bybit Inverse market metadata only; not a wallet/network identity. |
| `USD` | United States dollar (USD), ISO 4217 | `quoteCoin` for BTCUSD and ETHUSD; denomination of the one-USD contract face value | Candidate fiat denomination; not USDT, USDC, or a tokenized dollar. |

The exact provider codes are supported by the point-in-time Bybit responses below. Bitcoin.org/Ethereum.org and ISO 4217 support the canonical economic-unit descriptions; Bybit's product documentation supports the inverse underlying and quote-denomination semantics. Provider metadata alone does not prove cross-provider equivalence, so no Binance/OKX/other-exchange binding is implied.

## Current Bybit Inverse market observation

A fresh read-only query of the public V5 endpoint was performed on 2026-12-17. The request used `GET https://api.bybit.com/v5/market/instruments-info?category=inverse&limit=1000`. The local UTC observation timestamp, captured immediately before issuing the request, was `2026-12-17T12:32:52.788Z`. This is the observation time, not a timestamp supplied by Bybit. The response returned `retCode: 0`, `retMsg: OK`, and `result.category: inverse`.

| Symbol | `contractType` | `status` | `baseCoin` | `quoteCoin` | `settleCoin` |
|---|---|---|---|---|---|
| `BTCUSD` | `InversePerpetual` | `Trading` | `BTC` | `USD` | `BTC` |
| `ETHUSD` | `InversePerpetual` | `Trading` | `ETH` | `USD` | `ETH` |

This is a point-in-time observation of Bybit's **market instrument namespace**, not a durable listing guarantee and not evidence of deposit/withdrawal network identity. It reconfirms that the current inverse market metadata emits the exact provider references `BTC`, `ETH`, and `USD` for these two instruments. The observed price and lot-size filters are market-rule metadata and do not establish canonical asset identity; they are intentionally not copied into the reference manifest.

The separate V5 Get Coin Info endpoint documents `coin` plus per-chain `chain`, `chainType`, and `contractAddress` fields. No authenticated live BTC/ETH coin-info response was reviewed in this investigation; consequently no wallet/network binding is approved. A current authenticated response must be reviewed independently before any such binding is considered.

## Inverse derivative terms — separate evidence

The current public instrument response identifies both observed products as `InversePerpetual`, but the V5 instrument response schema does not expose a `contractSize` field. Bybit's separate Order Cost documentation explicitly states that inverse order quantity is denominated in USD and that **1 contract = 1 USD**. The same documentation says inverse contracts settle in their respective underlying coin; its UTA note distinguishes collateral from settlement: other eligible collateral assets may fund initial margin, while opening/closing fees remain payable in the respective settlement asset.

| Candidate | Product kind | Quantity / contract size | Settlement denomination | Account-margin qualification |
|---|---|---|---|---|
| BTCUSD | Inverse perpetual | 1 contract = 1 USD | BTC | Underlying-denominated inverse model; UTA may use other eligible collateral for initial margin. |
| ETHUSD | Inverse perpetual | 1 contract = 1 USD | ETH | Underlying-denominated inverse model; UTA may use other eligible collateral for initial margin. |

This supports the published manifest `contract_size` of exact amount `1` denominated by the canonical USD asset, with both contract reference margin asset and settlement asset equal to the canonical underlying for each product. ADR-0076 is **Accepted**: `margin_asset_id` represents the provider-defined contract reference margin denomination, not the complete set of assets an account may pledge. Bybit's UTA Cross/Portfolio collateral flexibility is account-level policy and does not change the BTC/ETH product-level margin, fee, or P&L settlement denomination.

The published canonical IDs are `instrument:btc-usd-1usd-inverse-perpetual` and `instrument:eth-usd-1usd-inverse-perpetual`. The explicit face-value component is intentional: the existing Binance COIN-M BTCUSD test catalog in `crates/candela-ingestion/tests/binance_coinm_discovery.rs` models a 100 USD contract, while Bybit's inverse contract is 1 USD. A shared symbol and payoff model do not make contracts with different face values the same canonical instrument.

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

## Scope boundaries and future follow-up

1. The 2026-12-17 pre-publication observation reconfirmed `BTCUSD` and `ETHUSD` as Trading `InversePerpetual` instruments with exact `baseCoin`, `quoteCoin`, and `settleCoin` values. The embedded-manifest test verifies that these values resolve through explicit Bybit bindings to the published canonical identities.
2. No Get Coin Info response is required for the narrowly scoped market-instrument bindings described above. If Candela later models Bybit deposits, withdrawals, or wallet balances, review current authenticated coin/chain records (`coin`, `chain`, `chainType`, `contractAddress`) and design that wallet reference scope separately before publishing any such binding.
3. The live instrument response confirms `quoteCoin: USD` for both contracts, and the published `asset:usd` record is backed by ISO 4217. Never infer USD from a symbol suffix or equate it with USDT, USDC, or a tokenized dollar.
4. For the current adapter, the exact Bybit market coin code is sufficient as an exchange-scoped market reference because the source endpoint and consumer are both in the instrument metadata namespace. Do not append a guessed network or imply wallet semantics. A future wallet/network integration must define an explicit disambiguating reference contract before adding bindings.
5. Opaque stable IDs have been assigned to the reviewed economic units and instrument identities. Every asset, binding, and instrument record carries a rationale, RFC 3339 review timestamp, and direct source URLs.
6. ADR-0076 is Accepted. Product-level terms for BTCUSD/ETHUSD are supported by the live instrument observation plus Bybit's official inverse margin and order-cost documentation. The initial records have passed manifest loading and canonical identity assertions. Keep account collateral policy outside canonical identity; future wallet/network references require a separate evidence and design review.

## Recommendation

The initial manifest publication is intentionally limited to the Bybit Inverse **market-instrument reference set**: `Bybit:BTC`, `Bybit:ETH`, and `Bybit:USD`, with canonical BTCUSD and ETHUSD inverse perpetual identities. The 2026-12-17 pre-publication live observation reconfirmed the exact codes consumed by the adapter, and every published record carries explicit provenance. The absence of authenticated coin/chain records continues to prohibit wallet/deposit/withdrawal bindings; it does not invalidate these market-only references. ADR-0076 is Accepted, so the product-level margin/settlement distinction is resolved. USDT, USDC, wrapped/bridged assets, wallet/network references, and account collateral policy remain outside this initial publication.

## References

- [ADR-0028 — Canonical asset and instrument metadata](../decisions/0028-canonical-asset-and-instrument-metadata.md)
- [ADR-0034 — Explicit exchange-scoped asset identity bindings](../decisions/0034-exchange-scoped-asset-identity-bindings.md)
- [ADR-0058 — Bybit Inverse canonical discovery adapter](../decisions/0058-bybit-inverse-canonical-discovery-adapter.md)
- [ADR-0075 — Application ownership and bootstrap of canonical market reference data](../decisions/0075-market-catalog-ownership-and-reference-data-bootstrap.md)
- [ADR-0076 — Derivative margin denomination and account collateral policy](../decisions/0076-derivative-margin-denomination-and-collateral-policy.md)
- [Canonical market reference manifest v1](../specifications/canonical-market-reference-manifest-v1.md)
