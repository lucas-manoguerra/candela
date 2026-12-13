# ADR-0072: Market Discovery Snapshot Scope and Completeness

- **Status:** Accepted
- **Date:** 2026-12-09

## Context

The candela-ingestion crate currently normalizes individual provider instruments
into DiscoveredInstrument records and applies finite MarketDiscoveryBatch values
atomically to MarketCatalog.

A batch guarantees atomic application of the records it contains. It does not
prove that those records represent every listing in an exchange market, that
all provider pages were fetched, or that the query covered every lifecycle
state. Consequently, an absent listing cannot safely be interpreted as
delisted.

All 16 current provider discovery adapters publish independent,
timestamp-ordered listing-status observations. MarketCatalog now exposes
deterministic iteration over its registered listings, which is a prerequisite
for a future reconciliation pass.

Provider pagination and status coverage are not uniform. Bybit V5
/v5/market/instruments-info explicitly does not paginate Spot, while Linear,
Inverse, and Options use nextPageCursor. Its default status coverage also
varies by category: Linear/Inverse default to Trading and PendingOpen,
Options default to PreLaunch, Trading, and Delivering, and Spot returns
Trading only. Additional status filters can therefore require multiple query
partitions to cover a category's full lifecycle universe.

The endpoint documentation does not establish a point-in-time snapshot token
for a multi-page traversal. Completing a cursor chain is therefore not, by
itself, proof that every page describes one atomic market state.

## Decision

### 1. Keep record batches distinct from market snapshots

MarketDiscoveryBatch remains the primitive for atomically applying a finite
set of normalized records. It must not imply full-market coverage or trigger
absence-based lifecycle changes.

A future MarketDiscoverySnapshot must carry explicit metadata for:

- Exchange.
- Normalized market category or product family.
- Query coverage, including whether filters restrict the intended universe.
- Observation time.
- Page/partition traversal state.
- Provider consistency guarantees, when documented.

### 2. Declare provider-specific query partitions without normalizing their filters

`MarketDiscoveryPartition` identifies one query partition using a non-empty,
opaque caller-defined key and declares whether that partition is required for
traversal completion. The key is intentionally not interpreted by the shared
ingestion layer: providers differ in lifecycle filters, category defaults, and
query mechanisms. A required partition must complete before traversal can be
complete; optional partitions do not gate that condition. This declaration
alone does not establish that the declared partitions cover every lifecycle
state or the full market universe. `MarketDiscoveryPartitionPlan` validates a non-empty set of unique partition
identifiers, preserves declaration order, and exposes required partitions
independently of optional ones. It does not track execution or establish
lifecycle-state coverage. Per-provider coverage evidence remains a separate
responsibility.
`MarketDiscoveryPartitionExecution` tracks one declared partition independently
from its immutable plan. Each accepted page must use the exact expected opaque
request cursor; `None` explicitly identifies the first request and a provider-
terminated chain, while an empty continuation token is invalid. Repeated
continuation tokens and cursor discontinuities are rejected without mutating
execution state. Completion and failure are terminal for that execution value;
a retry starts a fresh execution. This state proves only that one cursor chain
terminated, not that its partition covers all lifecycle states or the market.
`MarketDiscoveryPartitionPlanExecution` creates one execution state for each
partition in the immutable plan and aggregates traversal status. It reports
`Complete` only when at least one required partition exists and every required
partition has terminated successfully. A required failure reports `Failed`;
optional partitions neither gate completion nor fail the aggregate. Plans with
no required partitions report `NoRequiredPartitions`, never vacuous completion.
Unknown partition identifiers and invalid cursor transitions are rejected.
This aggregate still says nothing about lifecycle-state coverage, full-market
scope, or snapshot consistency.

### 2.1 Declare normalized lifecycle coverage per partition

`MarketDiscoveryLifecycleCoverage` allows a partition to declare the normalized
lifecycle states it is intended to query. The declaration is non-empty, rejects
duplicates, and excludes `TradingStatus::Unknown`: an unknown normalized
observation is not a queryable lifecycle state. A partition without this value
has unspecified lifecycle coverage.

This declaration is caller-supplied intent only. It is not provider evidence,
does not prove that an endpoint returns the declared states, and does not prove
that all relevant states or the market universe are covered. Provider-specific
endpoint semantics and evidence provenance must be modeled separately before
scope coverage can be established. Traversal completion and snapshot consistency remain independent.


### 2.2 Record lifecycle coverage evidence provenance

`MarketDiscoveryLifecycleCoverageEvidence` binds a partition's normalized state
set to a claim basis and a stable source reference. The basis distinguishes
observed response states, documented default behavior, documented lifecycle
filters, and an explicitly exhaustive lifecycle-universe contract. Only the last
category asserts exhaustiveness; a response observation, default-state list, or
filter mapping is not an exhaustive-universe guarantee.

The record is auditable metadata, not an automatic verification mechanism. The
source must be reviewed by the provider adapter maintainer, and the reference
must identify the exact contract or captured evidence supporting the claim. The
current provider capability matrix does not establish an exhaustive lifecycle
universe for any reviewed endpoint, so no provider should currently make that
strongest claim. This remains independent from traversal completion and
snapshot consistency.

### 2.3 Assess lifecycle coverage across required partitions

`MarketDiscoveryPartitionPlanExecution::assess_lifecycle_coverage` compares
an explicit caller-supplied expected lifecycle-state set with the union of
required-partition declarations and their attached evidence records. Its report
also identifies required partitions without declarations or provenance, and
expected states missing from either union. Optional partitions are excluded.

This is a diagnostic assessment, not a completeness verdict. Evidence remains
caller-supplied provenance and may represent an observation, documented default,
filter mapping, or an explicit exhaustiveness claim; the assessment does not
verify those sources or upgrade their claim strength. A state appearing in an
evidence union does not prove that every partition or the market universe is
covered. Traversal completion and snapshot consistency remain independent.

### 2.4 Record snapshot consistency evidence independently

`MarketDiscoverySnapshotConsistencyEvidence` records one caller assertion about
how a discovery traversal is expected to remain consistent. Its basis distinguishes
an asserted provider-issued snapshot token, a documented point-in-time provider
guarantee, and an explicit conservative confirmation policy. Provider-token
records retain the exact opaque token and a source reference; the other bases
retain their documentation or policy reference.

This is provenance metadata, not a verification mechanism. For a token-based
claim, the caller must establish that every relevant page used the same token
and that the provider documents its semantics. For a documented guarantee, the
reference must apply to the exact endpoint and scope. For a policy, the caller
must execute and validate the referenced confirmation steps. None of these
records implies traversal completion or full-market lifecycle coverage.

### 2.5 Assemble an independent snapshot assessment report

`MarketDiscoveryPartitionPlanExecution::assess_snapshot` produces a
`MarketDiscoverySnapshotAssessment` containing the caller-declared
`MarketDiscoveryScope`, the current required-partition traversal status, the
existing lifecycle-coverage diagnostic, and optional snapshot-consistency
provenance. These remain separately accessible fields; the report intentionally
has no aggregate completeness flag or reconciliation-ready result.

The caller is responsible for ensuring that the supplied scope describes the
same exchange, market family, and query represented by the partition plan. The
assessment does not validate provider semantics, inspect source references, or
verify consistency-token continuity or policy execution. In particular,
`FullMarket` remains declared intent, not proof that the provider universe was
exhaustively queried. The report is diagnostic metadata only and cannot enable
absence-based delisting.

### 3. Distinguish three independent properties

Snapshot handling must not collapse these concepts into one complete flag:

- **Traversal completion:** every required page in every declared query
  partition was fetched successfully and each cursor chain terminated.
- **Scope coverage:** the query partitions collectively cover the intended
  exchange/category universe rather than a filtered subset.
- **Snapshot consistency:** the provider guarantees, or the caller's explicit
  policy establishes, that the traversal is sufficiently consistent for
  absence-based decisions.

A filtered query may be fully traversed but is not a full market snapshot.
A cursor traversal may terminate but still lack a point-in-time consistency
guarantee.

### 4. Partial snapshots are non-destructive

Records observed in a partial or filtered snapshot may be applied through the
existing atomic batch path. Missing listings must not be changed based on
partial or filtered results.

A failed request, invalid response, cursor discontinuity, repeated cursor,
uncovered query partition, or provider error prevents traversal completion.

### 5. Absence reconciliation requires explicit evidence

A future reconciliation operation may infer `Delisted` from absence only when
all eligibility gates below are satisfied for the exact exchange and market
family. These are conjunctive requirements: passing one gate cannot compensate
for missing or weaker evidence in another. A missing, ambiguous, stale, or
unverifiable input blocks absence-based transitions.

#### 5.1 Reconciliation eligibility gates (design contract only)

1. **Exact scope identity.** The assessment must identify the exchange, market
   family, and exact effective query scope. Provider filters, category values,
   permissions, base-asset selections, lifecycle filters, and any other
   universe-restricting parameter must be represented. A generic
   `FullMarket` declaration or a caller-supplied scope value is not proof.
2. **Exhaustive universe coverage.** Provider-specific documentation or
   reviewed endpoint evidence must establish that the selected endpoint and
   query partitions enumerate the intended listing universe. Every lifecycle
   state relevant to that universe must be accounted for. Each required
   partition needs a reviewed provenance reference and an explicit explanation
   of why its response is exhaustive for its declared slice. Observed states,
   default response behavior, and filter support alone are insufficient.
   Unknown or unclassified lifecycle states block the gate.
3. **Successful traversal.** Every required partition and every page in each
   partition must complete without provider errors, malformed responses,
   cursor discontinuity, repeated cursor, or omitted required partitions.
   Optional partitions cannot compensate for an incomplete required partition.
   A plan with no required partitions is not eligible.
4. **Consistent observation.** The complete traversal must be tied to a
   provider-documented point-in-time guarantee or token whose semantics apply
   to every page and the exact query scope. If the provider offers no such
   guarantee, a separately specified conservative confirmation policy must
   define repeated observations, their separation, equality criteria, and
   failure behavior. Merely attaching a consistency-evidence record does not
   establish that the guarantee applies or that a policy was executed.
5. **Freshness and ordering.** The observation time and the maximum permitted
   snapshot age must be explicit. Before applying an absence transition, the
   implementation must ensure that no newer positive listing/status
   observation supersedes the snapshot's observation boundary. Ambiguous or
   equal-time conflicting observations block the transition.
6. **Absence semantics.** The provider contract must establish that omission
   from this exact exhaustive response means absence from the intended listing
   universe. Visibility flags, API permissions, temporary trading restrictions,
   scheduled delisting timestamps, and endpoint-specific filtering must not be
   interpreted as completed delisting without an explicit lifecycle contract.
7. **Canonical identity and bounded effects.** Every candidate absent listing
   must already have an unambiguous canonical listing identity and belong to the
   exact assessed scope. The operation may only append a `Delisted` status for
   those candidates; it must not delete listings, canonical instruments, asset
   references, or history.
8. **Atomic, conflict-aware application.** The snapshot records and any
   absence-derived status transitions must be staged against one catalog
   candidate and committed atomically. The operation must detect catalog
   changes that invalidate the assessed observation and reject conflicting
   concurrent updates rather than overwriting newer information.
9. **Auditable decision provenance.** The applied result must retain the
   assessment/snapshot identity, exact scope and partition plan, source
   references, consistency basis, observation time, and the specific gate
   evidence used. An operator must be able to explain why each absence-derived
   transition was permitted.

These gates define a future acceptance contract, not a runtime readiness API.
The current assessment types record caller declarations and provenance but do
not verify provider documentation, endpoint behavior, policy execution,
freshness, canonical candidate scope, or catalog concurrency. Therefore no
current assessment is sufficient to authorize absence reconciliation.
### 6. Preserve listing history; never delete canonical mappings

Reconciliation must retain the InstrumentListing and append a timestamped
ListingStatusSnapshot with TradingStatus::Delisted. It must not delete the
canonical instrument, asset references, listing identity, or historical status
observations.

A reconciliation timestamp must not overwrite a newer status observation.
Conflicting observations at the same timestamp must fail atomically; exact
replays remain idempotent.

### 7. Apply a snapshot and any reconciliation atomically

When implemented, record application and eligible absence reconciliation must
be staged against one catalog candidate. The original catalog must remain
unchanged if any record, status observation, or reconciliation step fails.

## Consequences

- MarketCatalog::listings() provides deterministic enumeration without
  exposing the internal listing index.
- The existing MarketDiscoveryBatch API remains backward-compatible and
  retains its current atomic semantics.
- No provider is considered reconciliation-ready solely because its parser
  currently consumes one response.
- Bybit requires category-specific pagination and status-partition coverage.
- Provider-specific transport and request orchestration remain outside the
  pure normalization adapters.
- The first implementation steps are a provider capability matrix, explicit
  snapshot scope/partition contracts, and provider-specific completeness
  evidence. Absence-based delisting must be a later, separately audited change.

## References

- Bybit V5 Get Instruments Info:
  https://bybit-exchange.github.io/docs/v5/market/instrument
- crates/candela-ingestion/src/market_discovery.rs
- crates/candela-domain/src/instrument/market_catalog.rs
- crates/candela-domain/src/instrument/market_catalog/status.rs

### Explicit effective query parameters

`MarketDiscoveryEffectiveQueryScope` supplements the normalized exchange/market
family and coverage-intent declaration with caller-supplied, non-secret provider
query parameters. Parameter keys are unique and sorted deterministically; values
remain opaque and are preserved exactly. This makes the declared query intent
comparable without embedding provider wire formats in the shared contract.

The type is not a capture of an HTTP request and cannot prove that the adapter
sent the declared parameters, that no additional restriction was applied, or
that the provider's response is exhaustive. Provider adapters must canonicalize
parameter values and must never place credentials, signatures, or secrets in
this metadata. `FullMarket` remains an intent declaration only. Effective query
scope must be correlated with the actual request and provider evidence before
it can contribute to any future reconciliation gate.

### Provider operation query descriptors

`MarketDiscoveryQueryDescriptor` binds the declared effective query scope to a
stable, opaque provider-operation identifier. The identifier is a semantic key
owned by the adapter, not a URL or endpoint path, and must not contain secrets.
This allows prepared query intent to identify which provider operation it
belongs to without coupling the shared contract to provider wire formats.

A descriptor is not an executed-request record: it does not prove that an
adapter built or sent a request, that the request matched the declared scope,
or that the provider accepted it. Actual request construction and observation
must be modeled separately when provider transports are introduced.

### Prepared page requests

`MarketDiscoveryPartitionExecution::prepare_page_request` produces an immutable
`MarketDiscoveryPreparedPageRequest` containing the operation descriptor, exact
partition identifier, and cursor currently expected by that pending traversal.
Preparation does not reserve or mutate the execution, so callers must prepare
again if traversal state changes before dispatch. The descriptor/partition
compatibility remains the adapter caller's responsibility. This value is not
proof of request construction, dispatch, or provider response; successful page
responses still advance traversal only through the existing cursor-validation
API. See ADR-0072.

### Recording pages against prepared requests

`MarketDiscoveryPartitionExecution::record_prepared_page` advances a partition
only when the prepared request names that exact partition and carries the
cursor currently expected by the execution. The plan-level equivalent selects
the partition by the request's opaque partition identifier. This prevents
recording a page against a different declared partition or replaying a stale
prepared cursor. Descriptor compatibility remains the adapter caller's
responsibility.

The adapter must call this transition only after receiving and validating the
provider response. The ingestion contract performs no I/O and does not validate
response payloads; the caller-supplied continuation cursor remains an input to
the state transition, not independently verified provider evidence.

### Prepared request execution identity

A prepared page request carries a private identity token shared with the exact
partition execution that created it. Recording validates this token in addition
to the partition identifier and current cursor, preventing an otherwise
identical request from advancing an independent execution. Cloning a partition
execution creates a fresh identity; cloning a prepared request retains its
origin identity. This is an in-process state-binding guarantee only: it does not
reserve execution state, prevent concurrent duplicate dispatch, validate the
query descriptor against the partition, or establish that a provider request or
response actually occurred. Cursor validation continues to reject replay after
a successful transition.

### First concrete provider query contract: Bybit Linear instruments-info

The first provider-specific page-query builder targets Bybit V5
GET /v5/market/instruments-info with category=linear. It requires an
explicit status partition and fixes limit=1000, the documented maximum.
The opaque prepared cursor is carried unchanged into the query parameters; URL
encoding remains the responsibility of a future HTTP transport adapter.

An explicit status filter is mandatory because Bybit documents that the default
Linear/Inverse response returns only Trading and PendingOpen instruments.
The builder recognizes PreLaunch, Trading, PendingOpen, Settling, Delivering,
and Closed as provider filter values. This is a provider-level status
vocabulary; the existing normalization maps multiple provider statuses to one
canonical lifecycle state. No exhaustive lifecycle coverage declaration is
inferred from the builder or from one successful page.

The baseCoin filter is deliberately rejected: Bybit documents that a baseCoin
query for Linear/Inverse can return USDT, USDC, and Inverse contract symbols
together, which is not a safe Linear-only scope. The builder also rejects any
undeclared parameter, a mismatched operation/exchange/market family, a
non-filtered query declaration, and a partition ID inconsistent with the
explicit status value.

This type is a validated provider-specific query model, not a serialized URL or
HTTP request. It performs no dispatch, response parsing, cursor advancement, or
provider evidence capture. The eventual adapter must serialize each parameter
once, issue the documented GET operation, validate the provider response, and
only then record the page against its prepared request.
### Bybit Linear lifecycle partition plan

The Bybit Linear adapter now declares six required status-filter partitions in
stable order: PreLaunch, Trading, PendingOpen, Settling, Delivering, and Closed.
Each partition records the canonical lifecycle state already used by the Bybit
metadata normalizer: PreLaunch and PendingOpen map to PreLaunch; Trading maps to
Trading; Settling and Delivering map to Suspended; Closed maps to Delisted.

Each declaration carries `DocumentedLifecycleFilter` provenance referencing
the provider's instruments-info status-filter documentation. This records that
the individual filters are documented; it does not assert that the six known
values form an exhaustive lifecycle universe. The plan therefore describes the
required traversal set only. It does not prove full-market scope, successful
page traversal, consistency across partitions, or readiness for absence-based
reconciliation. A future provider contract review must establish exhaustiveness
before upgrading the evidence basis.

Provider contract references (reviewed 2026-12-10):
- https://bybit-exchange.github.io/docs/v5/market/instrument
- https://bybit-exchange.github.io/docs/v5/changelog

### Validated Bybit Linear response pages

The Bybit Linear response-page validator composes the existing category-specific
instrument parser with the prepared page query. It validates the provider API
result and `result.category`, then requires every returned instrument's raw
provider status to match the exact status filter declared by the prepared
request. This prevents a page from advancing the wrong lifecycle partition.

The provider's `result.nextPageCursor` is retained byte-for-byte when non-empty;
an empty string is interpreted as the documented terminal marker, while a
whitespace-only value is rejected. The resulting page retains the prepared
request identity and can record progress only against the matching plan
execution. Replaying a page or recording it against a different execution is
rejected by the existing execution identity and cursor checks.

This layer performs no HTTP dispatch, response freshness assessment, snapshot
consistency verification, or exhaustive-universe proof. It validates a parsed
page against the declared query and records traversal progress only after that
validation succeeds. The existing instrument normalizer remains responsible
for typed instrument fields and canonical lifecycle normalization.

### Bybit Linear page-to-discovery conversion

A validated Bybit Linear page can be converted into a MarketDiscoveryBatch
using the existing explicit Bybit asset-reference bindings and canonical
derivative identity in MarketCatalog. Conversion walks the complete provider
page and returns a batch only when every instrument maps successfully. A
mapping error carries the zero-based provider response index; no partial batch
is exposed and no traversal cursor is advanced by conversion.

The caller applies the returned batch through the existing atomic catalog
application boundary. Only after successful application should it record the
page against its prepared partition execution. This ordering means a malformed
or unmappable instrument cannot advance traversal. Catalog application and
cursor recording remain separate operations; callers must serialize access to
the catalog and execution while processing a page. This layer does not combine
independent partitions into a snapshot, establish freshness or snapshot
consistency, or authorize absence reconciliation.