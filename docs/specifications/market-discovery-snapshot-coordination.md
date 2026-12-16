# Market discovery snapshot coordination

## Purpose and boundary

MarketDiscoverySnapshotCoordinator is a synchronous, provider-neutral state coordinator for one declared discovery operation. It binds one MarketDiscoveryQueryDescriptor to one MarketDiscoveryPartitionPlanExecution and keeps lifecycle-coverage expectations and optional consistency provenance with that operation.

The coordinator closes an ownership gap between independently valid types: a prepared page request carries a descriptor, but the lower-level partition-plan execution only validates partition identity, execution identity, and cursor progression. The coordinator additionally requires every request descriptor to match the operation being assessed.

The coordinator does not perform I/O or decide whether a snapshot is complete, exhaustive, consistent, or safe for absence reconciliation.

## Owned state

The coordinator is constructed from:

- one validated MarketDiscoveryQueryDescriptor, containing a stable provider-operation identifier and effective query scope;
- one MarketDiscoveryPartitionPlan, which declares required and optional partitions in stable order;
- one expected MarketDiscoveryLifecycleCoverage declaration;
- optional MarketDiscoverySnapshotConsistencyEvidence supplied by the caller.

It creates and owns one MarketDiscoveryPartitionPlanExecution. Its scope is derived from the descriptor; callers do not provide a second independent scope to the assessment operation.

## Page lifecycle

1. The caller chooses a declared partition to process.
2. prepare_page_request(partition_id) verifies that the partition exists and is pending, then prepares a MarketDiscoveryPreparedPageRequest using the coordinator's stored descriptor and that partition's exact expected cursor.
3. The provider adapter builds and sends the provider-specific request, receives the response, and validates its payload and pagination semantics.
4. Only after successful adapter validation does the caller pass the prepared request and next cursor to record_prepared_page.
5. The coordinator first compares the request's descriptor with its stored descriptor. A mismatch is rejected before the partition execution is mutated.
6. The underlying partition execution then validates the request's partition identity, execution identity, and exact requested cursor before advancing.

A prepared request is not a reservation and does not prove that an HTTP request was built or sent. If another page advances the partition first, a stale prepared cursor is rejected. Cloned or independent execution instances cannot consume each other's prepared requests.

The coordinator does not select a scheduling order. The caller may process required and optional partitions according to its own policy while preserving the plan's declared identities.

## Progress and assessment

The coordinator exposes partition progress and the aggregate MarketDiscoveryPartitionPlanExecutionStatus.

- Required partitions determine Pending, Complete, or Failed.
- Optional partitions do not block required completion and do not turn a completed required traversal into a failure.
- A plan with no required partitions reports NoRequiredPartitions, not Complete.
- A failed or terminal partition rejects further page preparation through the existing partition execution contract.

assess_snapshot derives MarketDiscoverySnapshotAssessment from the coordinator's descriptor scope, expected lifecycle coverage, consistency evidence, and current partition execution.

The assessment retains three independent dimensions:

1. required-partition traversal status;
2. caller-declared lifecycle coverage and its attached provenance diagnostics;
3. optional snapshot consistency provenance.

There is intentionally no combined completeness, snapshot-ready, or reconciliation-ready boolean. Completing traversal does not prove that the query covered the entire exchange market, that every lifecycle state was included, or that the provider returned a point-in-time-consistent snapshot.

## Error and mutation guarantees

- A descriptor mismatch is rejected before any partition execution mutation.
- Unknown partition identifiers are rejected without changing progress.
- Partition execution identity and cursor mismatches are delegated to the existing prepared-request state machine and remain fail-closed.
- Only the target partition changes when a valid page is recorded or a partition is marked failed.
- The coordinator does not partially apply normalized instrument batches to MarketCatalog. Atomic catalog application remains a separate ingestion responsibility.

## Responsibilities that remain outside the coordinator

- Provider-specific query serialization and validation that a partition identifier is meaningful for the descriptor.
- HTTP transport, authentication, rate limiting, retry/backoff, timeouts, cancellation, and concurrency.
- Response parsing, schema validation, and interpretation of provider pagination tokens.
- Verifying lifecycle-coverage evidence or provider snapshot-consistency claims.
- Durable snapshot storage, metadata history, catalog mutation, and absence-based delisting reconciliation.

The provider adapter remains the trust boundary for actual request/response semantics. The coordinator enforces internal operation identity and traversal state only.

## Relationship to ADR-0072

ADR-0072 defines fail-closed evidence and safety gates for future absence reconciliation. The coordinator implements only the state-binding and traversal orchestration needed to carry those independent evidence dimensions together. It does not satisfy the reconciliation gates by itself and must never be treated as a runtime authorization to infer absence or delist instruments.

## References

- [Market discovery scope and completeness (ADR-0072)](../decisions/0072-market-discovery-snapshot-scope-and-completeness.md).
- [Market discovery query descriptor](../../crates/candela-ingestion/src/market_discovery_query_descriptor.rs).
- [Partition plan execution](../../crates/candela-ingestion/src/market_discovery_partition_plan_execution.rs).
- [Prepared page request](../../crates/candela-ingestion/src/market_discovery_prepared_page_request.rs).
- [Snapshot assessment](../../crates/candela-ingestion/src/market_discovery_snapshot_assessment.rs).
- [Snapshot coordinator implementation](../../crates/candela-ingestion/src/market_discovery_snapshot_coordinator.rs).
