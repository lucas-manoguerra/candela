[Reading 33 lines from start (total: 33 lines, 0 remaining)]

# Initial roadmap

This roadmap is directional. Work will be split into small issues and pull requests with explicit acceptance criteria. The initial product is an analysis-only, read-only market workstation: no replay, order execution, simulated trading, community, or Candela user accounts. See [ADR-0030](decisions/0030-native-local-first-product-boundary.md) and [ADR-0031](decisions/0031-analysis-only-product-scope.md).

1. **Foundation and product scope:** confirm licensing, define product boundaries, and maintain a capability inventory for the trading terminal and charting experience.
2. **Desktop framework integration:** GPUI 0.3.0 is pinned and integrated into `candela-app`, with native platform backends enabled for Linux, Windows, and macOS. CI compiles the production app on Ubuntu 24.04, Windows 2025, and macOS 26 Intel. See [ADR-0002](decisions/0002-gpui-dependency-policy.md) and [ADR-0033](decisions/0033-native-gpui-desktop-shell.md).
3. **Desktop shell and UI foundation:** the native GPUI shell is integrated. GPUI Kit's published `gpui-component 0.13.0` artifact is incompatible with the pinned official GPUI 0.3.0 runtime, but upstream `main` at `dc8c190254a760486632b5a8f819ae7d9e360c2d` now targets that official runtime and is the candidate for a separate consumer-integration PR. Reusable controls, themes, virtualized collections, docking, persisted layouts, and application-specific panels remain follow-up work until that integration passes Candela CI; see ADR-0034.
4. **Core application model:** in progress. `candela-domain` includes instrument identity, timeframes, ordered watchlists, timezone-aware session templates, and weekly market-calendar composition. Date-specific closures and replacement schedules are modeled through `MarketDateOverride`. `MarketCalendar::period_containing` now aligns calendar intervals to stable local civil-date ranges; periods now expose lazy date iteration and `MarketCalendar::sessions_in` lazily resolves their effective sessions. Exact decimal `Price`, `Volume`, `Ohlc`, and `Ohlcv` values are defined independently of the chart library. `MarketBar` now composes these values with a UTC timestamp or local trading-date coordinate. `MarketBarSeries` now provides the ordered instrument/timeframe collection contract. `MarketTradeSeries` now supplies ordered raw trade observations with a stable tie-breaker for equal timestamps. `MarketCalendar::session_containing` resolves trades to the correct session and preserves the session start date across midnight. `MarketTradeAggregator` now converts ordered trades into exact OHLCV bars using session-anchored fixed intervals or calendar-aligned periods; out-of-session trades are rejected by default and no gaps are synthesized. Sourced exchange-holiday datasets with explicit provenance remain a separate evaluation. An append-only incremental fixed-interval aggregator now publishes open-bar snapshots and finalizes bars with monotonic event-time watermarks or explicit stream closure. Calendar-interval streaming remains deferred. Canonical instrument listings now associate one stable `InstrumentId` with exchange-specific symbols and normalized market products; see [ADR-0026](decisions/0026-canonical-instruments-and-exchange-listings.md). The in-memory `ListingCatalog` now resolves exact `(exchange, symbol, product)` keys, enforces canonical identity registration, makes exact replay idempotent, and rejects conflicting mappings; see [ADR-0027](decisions/0027-in-memory-exchange-listing-catalog.md). `AssetId` and `Asset` now separate stable asset identity from ticker/display metadata, while `CanonicalInstrument` explicitly models base/underlying and quote asset identities without relying on exchange symbols; see [ADR-0028](decisions/0028-canonical-asset-and-instrument-metadata.md). The in-memory `MarketCatalog` now enforces asset references, immutable stable-ID mappings, and Spot/Derivative consistency for listings; see [ADR-0029](decisions/0029-in-memory-canonical-market-catalog.md). The initial exchange and derivative taxonomy is defined in [ADR-0025](decisions/0025-exchange-and-derivative-market-taxonomy.md). Canonical trade identity and lifecycle event values are defined, and `MarketTradeLedger` applies new/corrected/cancelled events transactionally with replay idempotency, source identity validation, and cancellation tombstones. Provider message deduplication is persisted atomically with lifecycle events in `candela-storage`; provider-specific late-event ordering and correction semantics remain future work. Durable lifecycle-event storage and deterministic ledger/projection recovery are implemented in `candela-storage` using SQLite; see [ADR-0022](decisions/0022-durable-trade-event-journal-and-recovery.md), [ADR-0023](decisions/0023-provider-neutral-market-data-ingestion.md), [ADR-0025](decisions/0025-exchange-and-derivative-market-taxonomy.md), and [ADR-0026](decisions/0026-canonical-instruments-and-exchange-listings.md). `MarketTradeProjection` now stages lifecycle updates and fully recomputes OHLCV bars before atomically committing both views. See [ADR-0007](decisions/0007-timezone-aware-trading-sessions.md), [ADR-0008](decisions/0008-weekly-market-calendar-composition.md), [ADR-0009](decisions/0009-date-specific-market-calendar-overrides.md), [ADR-0010](decisions/0010-calendar-timeframe-period-alignment.md), [ADR-0011](decisions/0011-lazy-market-session-period-iteration.md), [ADR-0012](decisions/0012-exact-decimal-market-values.md), [ADR-0013](decisions/0013-timestamped-market-bars.md), [ADR-0014](decisions/0014-ordered-market-bar-series.md), [ADR-0015](decisions/0015-ordered-market-trade-observations.md), [ADR-0016](decisions/0016-market-calendar-session-lookup.md), [ADR-0017](decisions/0017-session-aware-trade-aggregation.md), [ADR-0018](decisions/0018-incremental-fixed-trade-aggregation.md), [ADR-0019](decisions/0019-stable-trade-identity-and-lifecycle-events.md), [ADR-0020](decisions/0020-transactional-market-trade-ledger.md), [ADR-0021](decisions/0021-transactional-correction-aware-ohlcv-projection.md), and [ADR-0022](decisions/0022-durable-trade-event-journal-and-recovery.md), [ADR-0023](decisions/0023-provider-neutral-market-data-ingestion.md), [ADR-0025](decisions/0025-exchange-and-derivative-market-taxonomy.md), and [ADR-0026](decisions/0026-canonical-instruments-and-exchange-listings.md).
5. **Chart integration:** the independently versioned `candela-chart` library is consumed through a narrow application-owned adapter; chart-domain code remains independent of GPUI. The GPUI panel currently projects exact domain OHLC values into finite chart presentation values and renders candlesticks through the renderer-neutral scene builder using deterministic synthetic data. Runtime/provider-backed market selection, historical/live data flow, multiple configured series and panes, and persisted chart-workspace state remain separate follow-up work; this demonstration does not indicate live-data readiness.
6. **Market data:** provider interfaces, streaming lifecycle, normalization, historical loading, and resilient error handling.
7. **Analysis workflows:** implement technical indicators, indicator configuration, drawing/annotation tools, multiple charts and panes, saved layouts, and chart-workspace persistence. Order entry, broker connections, positions, paper trading, and execution are explicitly out of scope.
8. **Hardening:** profiling, accessibility, platform validation, observability, security review, and release automation.

This roadmap does not imply that any listed capability is implemented. Each milestone requires design, tests, and documentation before release.

Provider-neutral ingestion has an accepted architecture contract (ADR-0023), and the initial provider set is Binance, OKX, BingX, LBank, Bitunix, and Bybit. The normalized exchange and derivative taxonomy is defined in ADR-0025. Provider metadata normalizers and canonical discovery adapters now cover the initial supported markets. A synchronous provider-neutral discovery snapshot coordinator binds the query descriptor, partition execution, and independent assessment evidence. The first concrete REST transport, selected by [ADR-0074](decisions/0074-first-provider-rest-transport-boundary.md), is implemented for Bybit V5 Inverse instruments-info in the focused `candela-provider-bybit` crate: its reusable `ureq`/Rustls client returns validated pages without mutating coordinator or catalog state. `candela-app` dispatches blocking requests through a bounded background worker, while mapping and catalog application remain separate application responsibilities. This transport is not an activation or readiness claim: the embedded canonical manifest now contains three curated assets, three Bybit market-metadata bindings, and two Bybit Inverse perpetual instruments. These records seed canonical identity only; no Bybit discovery service is configured at startup, and no live feed or exchange connectivity is implied. Retries, rate-limit scheduling, concurrency policy, authentication, WebSockets, historical backfill, other Bybit market categories, generic cross-provider transport abstractions, durable snapshots, and absence-based reconciliation remain deferred. Each feed must verify execution identity, correction, sequence, replay, and backfill guarantees before activation.

Exchange instrument trading rules are now modeled as immutable, listing-scoped snapshots with exact decimal price/quantity increments, minimum quantity, optional minimum notional, normalized trading status, and revision history in the in-memory `MarketCatalog`; see [ADR-0030](decisions/0030-versioned-exchange-instrument-trading-rules.md). Provider-specific filter normalization and durable rules history remain future work.

Exchange trading-rule snapshots now declare whether order quantities are expressed in base-asset units or contract counts, with an explicit asset-denominated contract size for the latter; see [ADR-0031](decisions/0031-explicit-derivative-order-quantity-denomination.md). This prevents interpreting exchange-specific derivative quantity steps without knowing their unit.

The initial candela-ingestion crate provides atomic application of provider-normalized instrument discovery batches to MarketCatalog. It stages changes and commits only when the entire batch passes domain consistency checks. Research records endpoint scope, pagination, lifecycle-state evidence, and documented consistency guarantees for the initial provider set; it does not declare any provider ready for absence reconciliation. `MarketDiscoveryScope` declares exchange, normalized market family, and caller-intended full-market versus filtered coverage. `MarketDiscoveryPartition` and `MarketDiscoveryPartitionPlan` describe provider-specific query partitions and required traversal. Cursor-chain validation and plan-level execution aggregate traversal status without treating optional partitions as required. Lifecycle declarations, evidence provenance, plan-level lifecycle coverage assessment, and snapshot consistency evidence are modeled independently. `MarketDiscoverySnapshotAssessment` now reports required-partition traversal status, caller-declared scope plus lifecycle coverage diagnostics, and optional consistency provenance as separate dimensions, without a combined completeness flag or reconciliation-ready result. ADR-0072 now defines nine conjunctive, fail-closed evidence and safety gates for any future absence reconciliation; these are design criteria only, not a runtime readiness capability. Additional provider transports, durable metadata history, and safe absence reconciliation remain future work. Snapshot operation binding and traversal are specified in [market discovery snapshot coordination](specifications/market-discovery-snapshot-coordination.md). See the [provider capability matrix](research/provider-market-discovery-capabilities.md), [ADR-0032](decisions/0032-atomic-provider-neutral-market-discovery.md), and [ADR-0072](decisions/0072-market-discovery-snapshot-scope-and-completeness.md).


Binance Spot exchangeInfo now has an isolated JSON normalizer that preserves exact price/quantity filters, notional applicability, and provider status. Canonical identity resolution remains intentionally separate; see [ADR-0033](decisions/0033-binance-spot-metadata-normalization.md).


Exchange-scoped asset identity bindings now map exact provider references to explicitly registered canonical `AssetId` values. They reject unknown targets and conflicting rebinds, and never infer identity from ticker equality; see [ADR-0034](decisions/0034-exchange-scoped-asset-identity-bindings.md). Canonical instrument resolution, mapping provenance, and durable reference history remain separate follow-up work.

Canonical Spot instrument lookup now uses the ordered pair of stable base/quote `AssetId` values and rejects duplicate canonical IDs for that pair; provider symbols remain listing metadata. Derivative identity resolution is deliberately deferred until contract denomination, margin, settlement, and expiry can be compared using sufficiently stable identities. See [ADR-0035](decisions/0035-canonical-spot-instrument-identity.md).

Canonical derivative identity now has an explicit provider-independent contract specification: lifecycle/expiry, linear or inverse model, margin and settlement assets, and positive per-contract size are keyed using stable `AssetId` values. `MarketCatalog` resolves only exact registered specifications and rejects duplicate canonical IDs for identical contract economics; incomplete legacy derivative metadata remains unindexed. Listing-specific quantity rules remain separate. See [ADR-0036](decisions/0036-canonical-derivative-instrument-identity.md).

Binance USD-M Futures `exchangeInfo` now has an isolated normalizer for contract lifecycle, expiry/onboarding timestamps, base/quote/margin ticker metadata, provider status, and exact symbol filters. It preserves unknown provider values and keeps canonical identity resolution and transport separate; see [ADR-0037](decisions/0037-binance-usdm-futures-metadata-normalization.md). Binance COIN-M Futures and the remaining exchange adapters remain separate tasks.

[executed on device: kurama (40f2ccbf-5f4a-4647-bab9-132ffd72bab3)]
Binance COIN-M Futures exchangeInfo now has an isolated normalizer preserving quote-denominated contract multipliers, distinct margin assets, contract-count filters, lifecycle timestamps, and raw provider states; see [ADR-0038](decisions/0038-binance-coinm-futures-metadata-normalization.md). Transport and canonical asset resolution remain separate.


OKX Spot public instrument metadata now has an isolated API v5 normalizer. It preserves exact price/base-quantity increments and minimums, keeps base-denominated limit size separate from USDT-denominated market size and USD-denominated amount limits, and retains raw provider state/rule type. API transport, order-level `tgtCcy`, and canonical identity resolution remain separate; see [ADR-0039](decisions/0039-okx-spot-metadata-normalization.md).


OKX SWAP and FUTURES public instrument metadata now have a dedicated derivatives normalizer. It preserves linear/inverse contract classification, settlement/margin currency, exact `ctVal` denomination, raw validated `ctMult`, contract-count trading limits, and raw provider lifecycle fields. SWAP, dated FUTURES, and FUTURES X-Perp are distinguished explicitly; see [ADR-0040](decisions/0040-okx-derivatives-metadata-normalization.md).


BingX Spot public symbol metadata now has an isolated normalizer preserving exact numeric trading constraints, quote-denominated notional bounds, raw status, side-specific API permissions, and provider lifecycle timestamps. JSON numeric tokens are parsed with `serde_json` arbitrary precision to avoid binary floating-point rounding; transport and canonical identity resolution remain separate. See [ADR-0041](decisions/0041-bingx-spot-symbol-metadata-normalization.md).


BingX USDⓢ-M perpetual contract metadata now has separate normalizers for contract specifications and the timestamped trading-rules endpoint. The adapter preserves exact provider decimals, base/settlement assets, leverage ceilings, permissions, status, and order limits without synthesizing tick/step increments from decimal precision. See [ADR-0042](decisions/0042-bingx-usdm-contract-metadata-normalization.md).


BingX Coin-M (CSwap) perpetual contract metadata now has an isolated normalizer. It preserves USD-denominated minimum contract/trade values, contract-count minimum quantity, price precision without inventing a tick increment, base-asset settlement semantics, raw status, and listing time. The public contract endpoint does not expose a contract multiplier or explicit margin metadata, so canonical derivative identity remains incomplete; see [ADR-0043](decisions/0043-bingx-coinm-contract-metadata-normalization.md).


LBank API V3 Spot instrument metadata now has an isolated normalizer. It preserves provider symbols and asset tickers, exact order quantity bounds, the documented decimal quantity increment, raw price precision without assuming a tick size, denomination-unspecified order amount bounds, fees, price ratios, and lifecycle state. The parser does not generate the required nanosecond request timestamp or perform transport; see [ADR-0044](decisions/0044-lbank-v3-spot-metadata-normalization.md).


LBank API V3 Linear futures instrument metadata now has an isolated normalizer. It preserves provider-native quantity constraints without guessing base-asset versus contract-count units, keeps price precision distinct from a tick increment, leaves minimum order amount denomination unspecified, and retains fee/lifecycle metadata. Risk-tier and margin data from the separate risk-limit endpoint remain a distinct follow-up; see [ADR-0045](decisions/0045-lbank-v3-linear-metadata-normalization.md).


LBank API V3 Linear futures risk-limit tiers now have an independent normalizer. It preserves symbol-scoped tier IDs, risk limits, margin ratios, maximum leverage, and maintenance-margin deductions as exact values without inventing a denomination for monetary fields; see [ADR-0046](decisions/0046-lbank-v3-linear-risk-limits.md).


Bitunix Spot pair metadata now has an isolated normalizer. It retains the provider pair ID, derives the documented BASEQUOTE request symbol from base/quote tickers, preserves decimal-place counts and unlabeled precision values without converting them into increments, and retains raw status/display metadata. See [ADR-0047](decisions/0047-bitunix-spot-pair-metadata-normalization.md).


Bitunix futures trading-pair metadata now has an isolated normalizer. It preserves explicitly base-denominated order volumes, leverage bounds/default, price-protection and funding-rate values, API support separately from market status, and exact UTC launch/delist times. Precision remains decimal-place metadata, and no contract multiplier or margin currency is inferred; see [ADR-0048](decisions/0048-bitunix-futures-market-metadata-normalization.md).


Bitunix futures position-tier metadata now has a separate normalizer. It retains symbol-scoped tiers, exact notional bounds without an assumed denomination, leverage ceilings, and maintenance-margin rates; see [ADR-0049](decisions/0049-bitunix-futures-position-tiers.md).


Bybit V5 Spot instrument metadata now has an isolated normalizer. It retains provider symbol IDs, raw margin/trading classifications, XStocks multipliers, exact price increments, order quantity/amount limits, deprecated fields, and price-limit ratios without applying undocumented denomination or conversion assumptions. Spot pagination is not implemented because the endpoint does not support it; transport and canonical identity resolution remain separate. See [ADR-0050](decisions/0050-bybit-v5-spot-metadata-normalization.md).


Bybit V5 Linear contract metadata now has a separate single-page normalizer. It preserves cursor pagination, explicit perpetual versus dated-futures lifecycle, exact leverage/price/quantity constraints, settlement ticker, funding and capability metadata, and the nested pre-market auction lifecycle. It does not infer margin denomination or native quantity units, and keeps pre-market phases distinct from contract expiry. See [ADR-0051](decisions/0051-bybit-v5-linear-metadata-normalization.md).


Bybit V5 Inverse contract metadata now has a dedicated single-page normalizer. It distinguishes inverse perpetuals from expiry futures, preserves pagination and settlement metadata, and models inverse order quantity as USD-denominated contracts (1 contract = 1 USD) rather than base-asset volume. Category-independent contract filters, JSON helpers, pre-listing metadata and parse errors are shared with the Linear normalizer to prevent validation drift. See [ADR-0052](decisions/0052-bybit-v5-inverse-metadata-normalization.md).


Bybit V5 Options metadata now has a dedicated single-page normalizer. It preserves cursor pagination, Call/Put classification, explicit expiry and settlement metadata, and exact price/quantity constraints. Strike is parsed only from recognized symbol formats and remains absent for unknown formats; order quantity is explicitly denominated in the underlying base asset. It reuses the common Bybit contract filters and parsing primitives without conflating Options with Linear or Inverse lifecycle models. See [ADR-0053](decisions/0053-bybit-v5-options-metadata-normalization.md).


Canonical derivative identity now supports options as a first-class contract kind. Option terms include exact expiry, positive strike, Call/Put direction, exercise style and cash/physical settlement style; all participate in the existing canonical derivative identity key. This prevents options from being misrepresented as dated futures and keeps provider symbols out of the domain. See [ADR-0054](decisions/0054-canonical-derivative-option-identity.md).


A Bybit Options discovery adapter now maps normalized option metadata into canonical discovery records. It requires explicit exchange-asset bindings and a pre-registered complete canonical option identity, never creates IDs or falls back to ticker matching, and projects only the shared price/quantity/status rules into the generic catalog. Discovery batches remain atomic; provider-specific constraints stay in the normalized provider model. See [ADR-0055](decisions/0055-bybit-options-canonical-discovery-adapter.md).


A Bybit Spot discovery adapter now resolves normalized symbols through explicit exchange-asset bindings and pre-registered canonical Spot pairs. It preserves provider symbols and emits no generic trading-rules snapshot where quantity increments or minimum-amount denomination are not established by the endpoint; see [ADR-0056](decisions/0056-bybit-spot-canonical-discovery-adapter.md).


Bybit Linear USD-M discovery now maps perpetual and dated futures through explicit base/quote/settlement asset bindings and registered canonical derivative terms. It models base-coin quantity units and publishes generic rules only from complete price/lot-size filters; provider-only notional and maximum-order limits remain in normalized metadata. See [ADR-0057](decisions/0057-bybit-linear-usdm-canonical-discovery-adapter.md).


Bybit V5 Inverse discovery now maps inverse perpetuals and dated futures through explicit base/quote/settlement asset bindings and registered canonical derivative terms. It preserves USD-denominated contract counts while modeling inverse margin and settlement in the underlying asset; generic rules are emitted only from complete price/lot-size filters. Provider-only notional and maximum-order constraints remain in normalized metadata. See [ADR-0058](decisions/0058-bybit-inverse-canonical-discovery-adapter.md).


A Binance Spot discovery adapter now resolves exchange symbols through explicit Binance asset-reference bindings and pre-registered canonical Spot pairs. It publishes standard limit-order rules only when both price and `LOT_SIZE` increments are available, while preserving market-order quantity and notional applicability constraints in provider metadata. See [ADR-0059](decisions/0059-binance-spot-canonical-discovery-adapter.md).


A Binance USD-M Futures discovery adapter now resolves base/quote/margin assets through explicit Binance bindings and maps supported perpetual and dated contracts to pre-registered canonical derivative identities. It models base-asset quantities, quote-denominated linear margin/settlement and notional rules, while rejecting unsupported delivery-phase lifecycle semantics. See [ADR-0060](decisions/0060-binance-usdm-canonical-discovery-adapter.md).


A Binance COIN-M Futures discovery adapter now preserves contract-count quantity units and the exact quote-denominated contract multiplier, maps inverse settlement to the underlying asset, and keeps the provider's collateral asset distinct. It supports perpetual and quarterly lifecycles with exact delivery instants and emits generic rules only from complete price/standard lot filters. See [ADR-0061](decisions/0061-binance-coinm-canonical-discovery-adapter.md).


An OKX Spot discovery adapter now resolves exact provider instrument IDs through explicit OKX asset bindings and pre-registered canonical Spot pairs. It maps base-asset quantity rules and conservative state while keeping limit/market maximum-size constraints in provider metadata. See [ADR-0062](decisions/0062-okx-spot-canonical-discovery-adapter.md).


An OKX SWAP/FUTURES discovery adapter now maps linear and inverse contracts through strict underlying-pair parsing plus explicit asset bindings. It preserves contract-count units, settlement denomination, X-Perp/perpetual and dated expiry semantics, and rejects non-unit ctMult until the canonical identity model can represent that multiplier independently. See [ADR-0063](decisions/0063-okx-derivatives-canonical-discovery-adapter.md).


A BingX Spot discovery adapter now resolves opaque provider ticker segments (including non-canonical forms) only through explicit exchange asset bindings. It maps base-quantity increments and quote-denominated minimum notional while retaining side-specific permissions and maximum order constraints in provider metadata. See [ADR-0064](decisions/0064-bingx-spot-canonical-discovery-adapter.md).


A BingX USD-M perpetual discovery adapter now resolves the exact BASE-QUOTE symbol and explicit base/settlement asset metadata through exchange bindings. It models linear base-asset quantity semantics but deliberately emits no generic rules snapshot: precision fields are not tick/step increments, and provider size/minimums remain in normalized metadata. See [ADR-0065](decisions/0065-bingx-usdm-canonical-discovery-adapter.md).


An LBank V3 Spot discovery adapter now resolves exact base/quote asset references into registered canonical Spot pairs. It preserves the documented base-quantity increment and provider limits, but emits no generic rules because pricePrecision is not a documented tick and minOrderAmount has no declared denomination. See [ADR-0066](decisions/0066-lbank-v3-spot-canonical-discovery-adapter.md).


A Bitunix Spot discovery adapter now resolves opaque base/quote provider tickers through explicit Bitunix asset bindings and retains the documented BASEQUOTE listing symbol. It deliberately emits no generic rules because the available precision fields and minimum-price semantics are insufficient to derive exact ticks and steps. See [ADR-0067](decisions/0067-bitunix-spot-canonical-discovery-adapter.md).


A Bitunix Futures discovery adapter now maps documented USDT-margined perpetuals using explicit base/quote bindings, base-asset quantity semantics, and USDT linear settlement. It deliberately emits no generic rules because precision values are decimal-place counts rather than ticks or steps, and preserves scheduled delisting separately from expiry. See [ADR-0068](decisions/0068-bitunix-futures-canonical-discovery-adapter.md).


An LBank V3 Linear discovery adapter now maps the perpetual product into canonical linear derivatives using explicit base/quote bindings, base-asset quantity semantics, and quote settlement. It retains exact quantity increments but emits no generic rules because no price tick is documented and minOrderAmount has no declared denomination. See [ADR-0069](decisions/0069-lbank-v3-linear-canonical-discovery-adapter.md).


A BingX Coin-M discovery adapter now maps inverse perpetuals using explicit BingX asset bindings and a caller-supplied, verified per-symbol USD face value. This is required because the public contracts endpoint omits contract face value and BingX documents different values across symbols; the adapter rejects a value that does not match a registered canonical identity and emits no fabricated trading rules. See [ADR-0070](decisions/0070-bingx-coinm-canonical-discovery-adapter.md).

Listing trading status is now retained independently from trading-rule snapshots. This allows discovery to preserve a provider's known Trading/Suspended/Delisted state even when exact generic price or quantity increments are unavailable. Status observations are timestamp-ordered and applied atomically with discovery records. BingX Spot, USD-M, and Coin-M adapters now publish these observations without requiring generic rules; the derivative adapters receive the observation timestamp explicitly. LBank Spot and Linear adapters, Bitunix Spot and Futures adapters, all Bybit Spot, Linear, Inverse, and Options adapters, and Binance Spot, USD-M, and COIN-M adapters, plus OKX Spot and SWAP/FUTURES adapters, now publish their normalized statuses through the same independent history, with explicit observation timestamps. Absence-based delisting reconciliation remains deferred until exchange/category scope, all lifecycle-state query partitions, page traversal completion, and provider snapshot-consistency guarantees (or a conservative confirmation policy) are modeled and verified. See [ADR-0072](decisions/0072-market-discovery-snapshot-scope-and-completeness.md) and [ADR-0071](decisions/0071-independent-exchange-listing-status-history.md).


Normalized lifecycle-state coverage can now be declared per market-discovery partition using `MarketDiscoveryLifecycleCoverage`; declarations reject empty sets, duplicates, and `TradingStatus::Unknown`. This remains caller intent, not verified provider evidence or proof of full-market coverage. A plan-level assessment now reports declared and evidence-recorded state unions and gaps against an explicit expected state set; it does not establish exhaustive lifecycle coverage or full-market scope. See [ADR-0072](decisions/0072-market-discovery-snapshot-scope-and-completeness.md).

Market discovery partitions can now carry `MarketDiscoveryLifecycleCoverageEvidence`, binding their normalized lifecycle-state declaration to a claim basis and a stable source reference. Observed states, documented defaults, documented filters, and an explicitly exhaustive lifecycle-universe contract are distinct claims. The evidence record is auditable metadata, not automatic source verification; no currently reviewed provider endpoint supports the exhaustive claim. See [ADR-0072](decisions/0072-market-discovery-snapshot-scope-and-completeness.md).

Snapshot consistency is represented independently through `MarketDiscoverySnapshotConsistencyEvidence`, which distinguishes provider-issued snapshot tokens, documented point-in-time guarantees, and explicit conservative confirmation policies. These records preserve provenance but do not verify token continuity, policy execution, traversal completion, or lifecycle coverage. See [ADR-0072](decisions/0072-market-discovery-snapshot-scope-and-completeness.md).

The ingestion query contract now also includes `MarketDiscoveryEffectiveQueryScope`, which records caller-declared non-secret provider query parameters in deterministic order alongside the normalized scope. This is query-intent metadata only: it does not capture or verify the actual request, establish exhaustive provider coverage, or authorize reconciliation. Provider adapters must canonicalize values and exclude secrets. See ADR-0072.

Market discovery query intent now has a `MarketDiscoveryQueryDescriptor` that
associates a stable provider-operation identifier with its declared effective
query scope. It is a prepared semantic descriptor only, not evidence of an
actual request or provider response. See ADR-0072.

The ingestion discovery contract can now prepare a typed page request from a
pending partition execution. `MarketDiscoveryPreparedPageRequest` binds the
operation descriptor to the partition and exact expected cursor without
mutating or reserving execution state; it is not evidence of a dispatched
request. See ADR-0072.

Prepared market discovery page requests can now advance a matching partition
execution only when the prepared partition identifier and exact cursor remain
current. The plan-level API routes a prepared request by its declared partition. Adapters remain responsible for calling
this transition only after receiving and validating the provider response; no transport
or response-payload validation is implemented by the ingestion contract. See ADR-0072.

Prepared page requests are now bound to the partition execution instance that
created them. Independent executions and cloned execution states receive fresh
identity tokens, while cloned request values retain their origin token. This
prevents cross-execution state advancement without claiming exclusive dispatch,
provider I/O, or response validation. See ADR-0072.

The first concrete provider-specific discovery query model now targets Bybit V5
Linear instruments-info. It requires an explicit lifecycle status partition,
uses the documented maximum page size (1000), carries the prepared cursor
unchanged, and rejects filters that could widen the request beyond Linear
contracts. It does not perform HTTP I/O or establish lifecycle exhaustiveness;
see ADR-0072 and the Bybit V5 instruments-info documentation.

Bybit Linear now has a provider-specific lifecycle partition plan containing
six required status filters. Each filter is mapped to the existing canonical
TradingStatus and carries documented-filter provenance, without claiming that
the listed statuses are an exhaustive lifecycle universe. Traversal of this
plan alone does not establish full-market coverage or reconciliation readiness;
see ADR-0072.

Bybit Linear discovery now validates each parsed instruments-info response page
against its prepared lifecycle query. Returned instruments must match the
requested status filter; non-empty pagination cursors are preserved exactly,
empty cursors terminate the partition, and whitespace-only cursors are rejected.
A validated page can advance only the plan execution instance that prepared it.
This adds no HTTP transport, snapshot consistency proof, or lifecycle
exhaustiveness claim; see ADR-0072.

Validated Bybit Linear pages can now be converted into complete canonical
MarketDiscoveryBatch values using the existing asset bindings and derivative
identity catalog. Conversion is page-atomic: a mapping failure identifies the
provider response index and returns no partial batch. The caller must apply the
batch successfully before recording the prepared page cursor. This keeps
canonical catalog application separate from traversal progress and does not
finalize a market snapshot; see ADR-0072.

Bybit V5 Inverse instrument discovery now has a typed prepared-page query contract and a required lifecycle partition plan. The shared query descriptor binds the Inverse operation, exchange, market family, filtered scope, category, and page limit; each prepared partition identifier supplies its exact lifecycle filter, and the cursor remains opaque. Documented filter provenance is retained without claiming exhaustive lifecycle coverage or snapshot consistency. HTTP transport remains a separate concern.

Bybit V5 Inverse discovery now exposes a canonical snapshot-coordinator factory. It binds the six required lifecycle partitions to the Inverse instruments-info operation and fixed category/limit parameters, deriving expected canonical lifecycle states from documented partition declarations without asserting lifecycle exhaustiveness or snapshot consistency. Each prepared partition request is compatible with the validated Inverse page-query contract. [ADR-0074](decisions/0074-first-provider-rest-transport-boundary.md) defines the isolated REST transport boundary; catalog application and cursor advancement remain separate caller responsibilities.

Canonical reference data and runtime catalog ownership are now defined by [ADR-0075](decisions/0075-market-catalog-ownership-and-reference-data-bootstrap.md). The versioned manifest schema/loader and application-owned single-writer `MarketCatalogRuntime` are implemented: the loader validates the complete provenance-bearing artifact transactionally, and the runtime keeps catalog plus provenance under one writer while exposing immutable snapshots. The checked-in manifest currently seeds three canonical assets (Bitcoin, Ether, and US Dollar), three Bybit market-metadata asset bindings, and two Bybit Inverse perpetual identities with explicit 1 USD face value and per-record provenance. These curated records are not runtime exchange listings, and their presence does not imply that a provider has been contacted. The desktop startup currently creates the catalog runtime without a configured discovery service; explicit provider-service configuration and GPUI consumers of catalog read models remain follow-up work. Runtime listings, status, and rules remain in-memory and are rebuilt from curated reference data plus future discovery after restart; durable catalog persistence and migration/recovery policy remain deferred.
