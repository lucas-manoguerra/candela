# ADR-0023: Provider-neutral market-data ingestion boundary

- Status: Accepted
- Date: 2026-12-08

## Context

The domain now defines canonical trade observations and lifecycle events, while `candela-storage` durably journals those events and rebuilds a correction-aware OHLCV projection. No provider integration exists yet. Connecting a vendor SDK directly to the domain or storage would couple financial rules to transport, authentication, vendor schemas, reconnect behavior, and provider-specific identity semantics.

An ingestion boundary must normalize provider messages without losing exact financial values or provenance, preserve canonical trade identity across corrections and restarts, establish deterministic ordering, reject or deduplicate replay safely, and hand accepted events to the durable projection coordinator. Provider event IDs, execution IDs, provider sequence numbers, and the domain's `TradeSequence` have different meanings and must not be conflated.

At the time this decision was accepted, storage atomically appended canonical lifecycle events but did not yet provide a durable provider-message inbox or fallback sequence allocator. Those capabilities were identified as prerequisites for safe message replay and restart-stable ordering. They have since been implemented in `candela-storage` (inbox schema v2 and sequence allocator schema v3); their presence does not itself implement provider ingestion or establish end-to-end exactly-once processing.

## Decision

- Introduce a future `candela-ingestion` crate as the provider-neutral application boundary. It may depend on `candela-domain` and `candela-storage`; neither lower-level crate may depend on ingestion, a provider SDK, a network client, or GPUI.
- Keep provider-specific transport and SDK integrations outside `candela-domain` and `candela-storage`. Initially they will be isolated behind adapter contracts and may live in focused provider crates or application integration modules. A separate crate is justified per provider when its dependency, lifecycle, or release surface warrants it; do not create empty provider crates preemptively.
- Separate the pipeline into three responsibilities: (1) provider transport receives raw messages and manages connection/reconnect concerns; (2) a provider adapter/normalizer validates vendor payloads and maps them to exact domain values plus explicit source provenance; (3) an ingestion coordinator resolves canonical identity/revision/order and submits the normalized `MarketTradeEvent` to `SqliteMarketTradeProjection`.
- Normalization must be deterministic and side-effect free for a given raw message and explicit adapter configuration. It must not perform database I/O, network requests, hidden clock reads, or generate canonical identity from mutable connection state.
- Preserve the distinction between identifiers: `ExternalTradeId` identifies an execution only within its configured `TradeSourceId`; a provider message/event ID identifies a delivered update and is a separate deduplication key; `MarketTradeId` identifies the logical execution in the domain; `TradeRevision` orders lifecycle versions for that canonical execution; provider sequence numbers describe only the ordering guarantees documented by that provider; `TradeSequence` is the domain's deterministic tie-breaker for equal timestamps.
- The configured `TradeSourceId` must be stable across process restarts and identify the provider/feed scope sufficiently to avoid collisions. Account, venue, channel, symbol, or session dimensions must be included only when the provider's uniqueness contract requires them. Never assume an external ID is globally unique.
- When an execution has a stable external execution ID, resolve it through `TradeSourceIdentity` and retain that mapping in the lifecycle journal. A new execution receives one canonical `MarketTradeId`; subsequent corrections/cancellations must resolve to that same ID. When a provider has no stable execution identity, the adapter must declare the limitation and the coordinator must not imply durable correction/deduplication guarantees. ID generation strategy is an ingestion concern, not a domain concern.
- Assign `TradeSequence` deterministically. Use a provider sequence only when its documented scope and ordering semantics satisfy the per-instrument ordering contract and collisions are checked. Otherwise use a per-instrument monotonic allocator whose state is durable and committed atomically with the corresponding event. Do not use arrival-time ordering or wall-clock timestamps as a substitute. The event journal already persists the assigned sequence, so replay never recomputes it.
- Treat provider-message deduplication separately from lifecycle idempotency. Exact replay of the same canonical trade revision is already idempotent in the domain journal; durable deduplication of a provider message requires an inbox key scoped by provider/feed and an atomic transaction that records the inbox key and appends the normalized event together. Add this to `candela-storage` before advertising exactly-once ingestion. A duplicate inbox key with identical payload is ignored; reuse with different payload is a conflict or quarantine condition, never silent overwrite.
- Keep the initial ingestion coordinator synchronous and deterministic. Network adapters may be asynchronous, but they must hand completed messages across a bounded channel/queue to the coordinator. Do not add an async runtime to the domain or storage crates. Backpressure, reconnect policy, subscription management, rate limits, and provider health belong to transport adapters/application orchestration.
- The durable event journal remains authoritative. The coordinator may publish downstream notifications only after `SqliteMarketTradeProjection::apply` has durably committed and published the corresponding projection. A crash after commit but before notification is repaired by replay; downstream delivery therefore needs its own cursor/outbox contract if durable delivery is required.
- Keep historical backfill and live streaming as separate ingestion modes sharing the same normalization and lifecycle contracts. Backfill ordering, pagination, overlap reconciliation, and live handoff must be explicit; do not assume provider response order is canonical.
- Do not select an SDK, websocket library, async runtime, serialization format, or message broker in this ADR. Evaluate each concrete integration against licensing, maintenance, platform support, protocol guarantees, resource use, and integration cost before adoption.

## Consequences

- The domain remains provider-neutral and can be tested without network access. Storage remains responsible for durable canonical events and projection consistency.
- Provider-specific semantics are isolated at the adapter boundary; the ingestion coordinator owns cross-provider identity, revision, and ordering invariants.
- End-to-end exactly-once processing is not claimed. The atomic provider-message inbox and durable per-instrument fallback sequence allocator are implemented in `candela-storage`; provider-specific ordering guarantees, execution normalization, canonical event coordination, and downstream delivery remain prerequisites for an integrated provider pipeline.
- Providers without stable execution IDs cannot safely support corrections/cancellations across restarts unless an adapter can derive a stable identity from a documented immutable key. Heuristic matching by timestamp/price/volume is not acceptable as canonical identity.
- Async transport can evolve independently from the deterministic synchronous ingestion core. Bounded queues and explicit backpressure prevent network bursts from causing unbounded memory growth.
- No provider integration is implemented by this decision. Concrete adapter APIs will be introduced with the first provider and validated against captured, sanitized protocol fixtures plus deterministic replay tests.

## Validation requirements for the first implementation

- Normalization tests cover exact decimal parsing, timestamp/timezone conversion, malformed payload rejection, source namespace construction, and documented provider sequence semantics.
- Replay tests prove that the same provider message cannot create duplicate lifecycle effects and that conflicting reuse is surfaced.
- Restart tests prove canonical source-identity mapping and sequence allocation remain stable across process recovery.
- Correction and cancellation tests prove provider updates target the original canonical trade identity and rebuild affected OHLCV buckets.
- Backfill/live-overlap tests prove deterministic reconciliation independent of delivery order.
- Failure-injection tests cover database commit failure, queue saturation, reconnect/replay, and process termination between durable commit and downstream notification.
- No provider SDK, transport, or async dependency may appear in `candela-domain` or `candela-storage`.

## Implementation status (2026-12-08)

The first durable provider-message inbox is implemented in candela-storage:

- SQLite schema version 2 adds an append-only provider_messages table keyed by instrument, stable TradeSourceId, and ProviderMessageId.
- The inbox row references the canonical journal event. The key and event append are committed in one BEGIN IMMEDIATE transaction; a failed inbox insert rolls back the event append.
- Exact message replay is ignored, a new message key for an identical lifecycle event is recorded without duplicating the event, and conflicting reuse of a message key is rejected.
- The inbox is recovered implicitly with the authoritative event journal; no in-memory deduplication state is required after restart.
- This storage capability provides durable message-level idempotency, not end-to-end exactly-once ingestion. At the time of this implementation note, the ingestion coordinator, provider adapters, durable fallback `TradeSequence` allocator, downstream outbox/cursor, and provider-specific ordering guarantees remained separate work; the allocator was subsequently implemented under [ADR-0024](0024-durable-trade-sequence-allocation.md).

The initial provider set was selected after this ADR: Binance, OKX, BingX, LBank, Bitunix, and Bybit. Their normalized exchange and derivative market taxonomy is defined in [ADR-0025](0025-exchange-and-derivative-market-taxonomy.md).

## Current implementation status (2026-12-17)

- `candela-storage` schema v2 persists append-only provider-message inbox keys scoped by instrument, stable source namespace, and message ID. Inbox keys reference canonical journal events and are committed atomically with event insertion; exact replay is idempotent and conflicting reuse is rejected.
- `candela-storage` schema v3 persists a per-instrument fallback sequence high-water mark as canonical unsigned decimal text. Event sequence and inbox writes advance the high-water mark in the same SQLite transaction; recovery validates it against the journal. Migration from earlier schema versions reconstructs the high-water mark from existing journal events.
- The public storage API exposes `apply_ingested`, `apply_new_trade`, and `apply_ingested_new_trade` for these contracts. ADR-0024 records the allocator decision.
- Provider execution transport, provider-specific normalization, canonical trade identity/revision/order coordination, historical/live reconciliation, and downstream outbox/cursor are not integrated. Therefore end-to-end exactly-once ingestion and provider ordering guarantees are not claimed.
