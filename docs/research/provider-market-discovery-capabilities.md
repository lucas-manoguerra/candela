# Provider Market Discovery Capability Matrix

- **Status:** Research baseline
- **Last reviewed:** 2026-12-09
- **Scope:** Initial Candela discovery adapters for Binance, OKX, BingX, LBank, Bitunix, and Bybit.

This document records what the referenced public instrument endpoints document today. It is deliberately conservative: an endpoint that returns an array of instruments is not automatically a complete, point-in-time market snapshot. Unknown means that the reviewed endpoint documentation does not establish the property; it does not mean the provider cannot support it through another endpoint or workflow.

## Capability dimensions

- **Endpoint scope:** the market family selected by the endpoint/category and any optional query filters.
- **Traversal:** whether the endpoint documents cursor/page traversal. A single response is not proof of completeness unless the provider documents the returned universe.
- **Lifecycle coverage:** which states are returned by default and which additional state partitions are documented or required.
- **Consistency:** whether the provider documents a snapshot token, stable cursor, or equivalent point-in-time guarantee across a traversal.
- **Reconciliation readiness:** remains disabled until scope, all required lifecycle partitions, traversal completion, and consistency policy are verified together.

## Provider matrix

| Provider / market | Public endpoint and scope controls | Traversal model | Lifecycle coverage evidence | Consistency evidence |
|---|---|---|---|---|
| Binance Spot | `GET /api/v3/exchangeInfo`; optional `symbol`, `symbols`, `permissions`, and `symbolStatus` filters. Omit filters for the broadest endpoint response. | No page/cursor parameter documented. | Response contains symbol status. `symbolStatus` explicitly narrows results; permission filtering also changes scope. The docs describe default permission inclusion, not an exhaustive lifecycle-state universe. | No point-in-time token or multi-request consistency guarantee documented. |
| Binance USDⓈ-M Futures | `GET /fapi/v1/exchangeInfo`; exchange-wide symbol/rule response, no request parameters. | No page/cursor parameter documented. | Response contains symbol status; reviewed endpoint documentation does not enumerate a complete lifecycle-state partition contract. | No point-in-time token or consistency guarantee documented. |
| Binance COIN-M Futures | `GET /dapi/v1/exchangeInfo`; exchange-wide symbol/rule response, no request parameters. | No page/cursor parameter documented. | Response contains contract status; reviewed endpoint documentation does not enumerate a complete lifecycle-state partition contract. | No point-in-time token or consistency guarantee documented. |
| OKX Spot | `GET /api/v5/public/instruments?instType=SPOT`; `instType` selects the instrument family. | No pagination parameters documented for this endpoint. | Each instrument exposes `state`; the reviewed public endpoint documentation does not establish that every historical/non-trading lifecycle state is included. | No point-in-time token or consistency guarantee documented. |
| OKX Derivatives (SWAP/FUTURES) | `GET /api/v5/public/instruments`; `instType` selects `SWAP` or `FUTURES`; optional `instFamily` narrows the family. | No pagination parameters documented for this endpoint. | Each instrument exposes `state`; `instFamily` is a scope filter. Complete lifecycle-state coverage is not established by the reviewed endpoint contract. | No point-in-time token or consistency guarantee documented. |
| BingX Spot | `GET /openApi/spot/v1/common/symbols`; optional `symbol`, omitted to request all available pairs. | No page/cursor parameters documented. | Symbol objects expose status and trading capability fields. Documentation describes available pairs, not a complete history of all lifecycle states. | No point-in-time token or consistency guarantee documented. |
| BingX USDⓈ-M Perpetual | `GET /openApi/swap/v2/quote/contracts`; optional `symbol`, omitted to request all available perpetual contracts. | No page/cursor parameters documented. | Contract metadata is returned; the reviewed public contract-info documentation does not define all lifecycle-state partitions. | No point-in-time token or consistency guarantee documented. |
| BingX Coin-M Perpetual | Contract discovery uses the BingX swap contract metadata family. The exact full-universe and margin-settlement partition semantics still require provider-specific confirmation. | No page/cursor contract established by the reviewed material. | Do not infer complete Coin-M lifecycle coverage from a returned contract array. | No point-in-time token or consistency guarantee documented. |
| LBank Spot | `POST /api/v3/market/symbols` with `category=spot`; optional `symbol` narrows the query. | No page/cursor parameters documented. | `status` and `state` are returned; documentation states Spot `state` is always `1`. This is not evidence of full lifecycle-state coverage. | No point-in-time token or consistency guarantee documented. |
| LBank Linear | `POST /api/v3/market/symbols` with `category=linear`; optional `symbol` narrows the query. | No page/cursor parameters documented. | `status` (`online`/`offline`) and `state` (`1` trading / `0` halted) are returned. The endpoint does not document a complete historical lifecycle universe. | No point-in-time token or consistency guarantee documented. |
| Bitunix Spot | `GET /api/spot/v1/common/coin_pair/list`; no query parameters. | No page/cursor parameters documented. | `isOpen` reports whether a pair is open; `isShow` is visibility, not lifecycle state. Full lifecycle coverage is not documented. | No point-in-time token or consistency guarantee documented. |
| Bitunix Futures | `GET /api/v1/futures/market/trading_pairs`; optional `symbols` filters the requested pairs. | No page/cursor parameters documented. | `symbolStatus` includes `OPEN`, `CANCEL_ONLY`, and `STOP`; `delistTime` is a scheduled delisting timestamp, not proof of completed delisting. The docs do not establish all lifecycle partitions. | No point-in-time token or consistency guarantee documented. |
| Bybit Spot | `GET /v5/market/instruments-info?category=spot`; Spot does not support cursor pagination. | Single response; `limit` and `cursor` are invalid for Spot. | Default returns `Trading` only. This is not full lifecycle coverage. | No point-in-time token documented. |
| Bybit Linear | `GET /v5/market/instruments-info?category=linear`; supports `limit` and `cursor`; `status` can partition lifecycle states. | Cursor pagination via `nextPageCursor`; every page must be fetched. | Default returns `Trading` and `PendingOpen`; `PreLaunch` requires an explicit status query. Other documented states include `Settling`, `Delivering`, and `Closed`; verify endpoint behavior per state before declaring coverage. | Cursor traversal is documented; a point-in-time snapshot guarantee is not. |
| Bybit Inverse | `GET /v5/market/instruments-info?category=inverse`; supports `limit` and `cursor`; `status` can partition lifecycle states. | Cursor pagination via `nextPageCursor`; every page must be fetched. | Default returns `Trading` and `PendingOpen`; `PreLaunch` requires an explicit status query. Other documented states include `Settling`, `Delivering`, and `Closed`; verify endpoint behavior per state before declaring coverage. | Cursor traversal is documented; a point-in-time snapshot guarantee is not. |
| Bybit Options | `GET /v5/market/instruments-info?category=option`; supports `limit`, `cursor`, `status`, and `baseCoin`. | Cursor pagination via `nextPageCursor`; every page must be fetched. | Default base coin is BTC; `baseCoin=All` is required to request all option symbols. Default states are `PreLaunch`, `Trading`, and `Delivering`; additional status partitions require explicit queries. | Cursor traversal is documented; a point-in-time snapshot guarantee is not. |

## Interpretation and implementation constraints

1. **No provider is reconciliation-ready based on this matrix alone.** No reviewed endpoint establishes a sufficiently strong point-in-time guarantee for absence-based delisting.
2. **A non-paginated endpoint still needs a documented universe contract.** A successful HTTP response and a parsed array only establish that one response was received.
3. **Filters are part of the snapshot scope.** A symbol, family, permission, status, category, or base-asset filter must be represented in the declared query partition. A filtered traversal must never reconcile listings outside its exact scope.
4. **Lifecycle status and visibility/capability are distinct.** Fields such as `isShow`, API-trading flags, `CANCEL_ONLY`, scheduled `delistTime`, and current trading state must not be conflated.
5. **Provider-specific pagination must be explicit.** Bybit requires cursor-chain validation for Linear, Inverse, and Options; Spot is non-paginated. Other providers currently have no pagination contract documented in the reviewed instrument endpoints.
6. **Consistency must remain an independent dimension.** Do not promote a completed traversal to a consistent snapshot without a provider guarantee or an explicit conservative confirmation policy.
7. **Unknown is fail-closed.** Missing evidence means no absence-based status transition. Existing positive observations may still be applied through `MarketDiscoveryBatch`.
8. **Eligibility is conjunctive and auditable.** Before any future absence reconciliation, validate exact effective query scope, exhaustive provider-universe and lifecycle coverage, successful required-partition traversal, point-in-time consistency or an executed conservative confirmation policy, snapshot freshness and ordering, provider omission semantics, canonical candidate identity, conflict-aware atomic application, and retained decision provenance. See the eligibility contract in ADR-0072, section 5.1.

## Evidence and source documentation

- Binance Spot REST API, Exchange Information: https://developers.binance.com/docs/binance-spot-api-docs/rest-api/general-endpoints#exchange-information
- Binance USDⓈ-M Futures, Exchange Information: https://developers.binance.com/docs/derivatives/usds-margined-futures/market-data/rest-api/Exchange-Information
- Binance COIN-M Futures, Exchange Information: https://developers.binance.com/docs/derivatives/coin-margined-futures/market-data/rest-api/Exchange-Information
- OKX API v5, Get instruments (public): https://www.okx.com/docs-v5/en/#public-data-rest-api-get-instruments
- BingX Spot API, Get Spot Trading Symbols: https://github.com/BingX-API/api-ai-skills/blob/main/skills/spot-market/api-reference.md
- BingX Swap API, Get Contract Info: https://github.com/BingX-API/api-ai-skills/blob/main/skills/swap-market/api-reference.md
- LBank API v3, Get Trading Product Information: https://www.lbank.com/apidocs/api-reference/market-data/get-instruments/
- Bitunix Spot API, Query trading pair data: https://www.bitunix.com/api-docs/spots/en_us/public/
- Bitunix Futures API, Get Trading Pairs: https://www.bitunix.com/api-docs/futures/market/get_trading_pairs.html
- Bybit V5, Get Instruments Info: https://bybit-exchange.github.io/docs/v5/market/instrument

BingX's public API references above are maintained in the BingX-API GitHub organization. They are useful endpoint references, but any production capability declaration should be revalidated against the provider's currently published OpenAPI specification and live behavior before it is treated as a guarantee.

## Relationship to ADR-0072

This matrix is the research baseline for the capability-matrix and typed-snapshot work required by [ADR-0072](../decisions/0072-market-discovery-snapshot-scope-and-completeness.md). It does not change runtime behavior, enable delisting reconciliation, or declare any provider complete. Provider transport orchestration remains a separate future concern.


A runtime `MarketDiscoveryLifecycleCoverage` value is only a caller-declared set of normalized states attached to a query partition. It is not evidence that the provider endpoint includes those states; provider endpoint semantics and evidence provenance must be established separately.

`MarketDiscoveryLifecycleCoverageEvidence` records the provenance reference and
claim basis for a partition's declared states. An observed response proves only
that the listed states were seen; documented default behavior and documented
filters describe endpoint behavior but do not prove the complete lifecycle
universe. `DocumentedExhaustiveLifecycleUniverse` must be reserved for an exact
provider contract that explicitly guarantees exhaustive lifecycle coverage.
The reviewed matrix currently establishes no such guarantee for the supported
providers. Evidence records are auditable assertions, not automatic source
verification.
