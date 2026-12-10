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

A future reconciliation operation may infer Delisted from absence only when:

1. The snapshot scope identifies the exact exchange and market category.
2. The query is proven to cover the entire intended listing universe, including
   relevant lifecycle states.
3. Every required page and query partition completed successfully.
4. Provider consistency guarantees or an explicit conservative confirmation
   policy make absence reliable enough for a lifecycle transition.

Until these conditions are modeled and verified per provider, absence-based
delisting remains disabled.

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
