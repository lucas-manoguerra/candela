# ADR-0019: Stable trade identity and lifecycle events

- Status: Accepted
- Date: 2026-12-08

## Context

`MarketTrade` is an immutable normalized execution value. `TradeSequence` orders executions by `(timestamp, sequence)`, but it is not a durable identity: it may repeat at different timestamps and its ordering role must not be overloaded for deduplication. The batch and streaming aggregators currently consume append-only observations. Provider corrections and cancellations therefore need an explicit lifecycle contract before they can safely affect historical bars.

Provider identifiers are not globally unique and may be absent, recycled, or scoped to a particular feed, venue, account, or connection. A provider event identifier is also not necessarily the same thing as the identity of the execution being revised. The domain must preserve this distinction without prescribing any provider's identifier format or generating IDs itself.

## Decision

- Introduce an opaque `MarketTradeId` as the canonical identity of one logical execution. It is supplied by the ingestion/normalization boundary and is unique within the instrument-scoped trade ledger that consumes it. The domain does not generate IDs or assume UUIDs, provider IDs, or globally unique values.
- Keep `TradeSequence` exclusively as an ordering tie-breaker. The pair `(timestamp, sequence)` remains the ordering key for normalized trade observations; it is not a substitute for `MarketTradeId`.
- Model provider identity separately as `TradeSourceIdentity`, the pair of an opaque `TradeSourceId` namespace and an `ExternalTradeId`. The namespace must identify the provider/feed scope in which the external ID is unique. External identities are optional and are not canonical trade identities.
- Introduce a non-zero `TradeRevision` supplied by the normalization boundary. Revision numbers are strictly increasing per `MarketTradeId`, start at one, and need not be contiguous. They are independent of timestamps, `TradeSequence`, and provider event sequence numbers.
- Represent lifecycle input as a closed `MarketTradeEvent` enum with `New`, `Corrected`, and `Cancelled` variants. New and corrected events carry the complete replacement `MarketTrade` value; cancellation carries no trade payload. Every event carries the canonical ID, revision, and optional source identity.
- Treat a correction as replacement of the complete normalized execution, not as a partial field patch. It may change timestamp, sequence, price, or volume. A cancellation retracts the logical execution.
- Consumers apply lifecycle events transactionally per canonical trade ID. An exact replay of an already-applied revision is idempotent. A lower revision is stale and ignored/rejected according to the consuming API. Reusing a revision with different event content is a conflict. A higher revision supersedes the prior state; revision gaps are allowed because upstream systems may omit intermediate versions.
- A `New` event may establish an identity only once. Repeated `New` events are idempotent only when their revision and content match; a different payload or a later `New` for the same ID is a lifecycle conflict. `Corrected` and `Cancelled` require an existing identity in the future stateful ledger contract.
- Keep source-to-canonical identity mapping, ID allocation, provider event deduplication, and provider-specific normalization in ingestion adapters. Do not resolve collisions across feeds by guessing from timestamp/price/volume.
- Do not change `MarketTrade`, `MarketTradeSeries`, batch aggregation, or the append-only stream aggregator in this step. A subsequent bounded change will add a stateful lifecycle ledger/replay contract and define how affected bars are recomputed. The existing append-only aggregator remains unsuitable for corrections.
- Do not add dependencies.

## Consequences

- Canonical execution identity, provider provenance, event revision, and ordering are distinct concepts with explicit types.
- Normalized trade values remain immutable and can continue to be used by batch and append-only aggregation unchanged.
- Deterministic replay is possible when adapters preserve canonical IDs, revisions, source identity, and normalized event content.
- Consumers can detect exact duplicates, stale revisions, and conflicting reuse of a revision without relying on market timestamps or sequence numbers.
- Provider adapters remain responsible for assigning stable canonical IDs when a feed does not supply a usable execution ID. Their allocation strategy must be deterministic across replay if replay stability is required.
- Corrections and cancellations are represented but are not yet applied to series or bars. No existing API silently gains mutation or correction behavior.

## Validation

The initial implementation validates opaque identifier values and non-zero revisions, and tests lifecycle event construction and payload distinctions. Follow-up ledger work must test idempotent replay, stale revisions, conflicting revisions, revision gaps, unknown identities, corrections that move order keys, cancellation, and deterministic recomputation of every affected bar. Workspace CI validates formatting, linting, compilation, tests, and documentation.
