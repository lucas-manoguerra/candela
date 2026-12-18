# ADR-0078: Incremental chart data projection and safe rebuild boundaries

- Status: Accepted
- Date: 2026-12-18
- Issue: #193

## Context

The chart workspace receives market updates that are usually either a new tail bar or a replacement of the latest open bar. Recalculating every indicator and rebuilding every renderer-facing series projection for each such update makes steady-state streaming cost grow with the complete chart history.

At the same time, historical corrections, truncations, full replacements, and expired change journals cannot be safely represented as a tail-only mutation. The application needs a precise boundary between incremental updates and authoritative rebuilds.

## Decision

### 1. Keep persistent indicator state beside the model-owned series

The workspace retains an incremental Wilder RSI accumulator configured with the same period and validation rules as the batch RSI implementation. ChartModel remains the semantic owner of the RSI output series; the accumulator is only the computation state needed to update that output efficiently.

### 2. Consume the model's retained change journal

The workspace reads ordered ChartDataChange batches since its last consumed revision. It applies supported tail operations in order:

- append a newly closed or currently forming bar to the shared time domain and OHLC series;
- replace the last bar without changing the time domain or index map;
- update the persistent RSI accumulator with push or replace_last;
- update the model-owned scalar RSI series and the renderer-facing snapshots consistently.

A successful batch advances the consumed revision only after every corresponding projection has been updated.

### 3. Rebuild on any non-tail or incomplete history transition

The application performs a full, deterministic projection rebuild when the journal reports historical correction, truncation, full replacement, or a revision gap/overflow. It does not attempt to infer missing updates or patch an incomplete history.

The batch RSI implementation remains the reference for equivalence tests and for safe reconstruction from the current model-owned OHLC history.

### 4. Keep renderer projections revision-keyed

Renderer-facing SeriesBuffer and SeriesIndexMap snapshots are derived caches. They are refreshed only when the underlying series or shared time domain changes. Replacing the latest bar updates the final data point but does not rebuild the time-domain index map.

Tail extension of SeriesIndexMap is provided by the engine API and is consumed by the subsequent pane-layout/index-map integration.

### 5. Preserve transactional consistency

If an incremental update fails validation or arithmetic checks, the workspace must not publish a partially updated combination of OHLC, RSI, and renderer caches. It falls back to a rebuild from the authoritative ChartModel state or reports the underlying error without advancing its consumed revision.

## Consequences

- Normal streaming work is proportional to the number of changed bars, not total history length.
- Latest-bar replacements do not rebuild the shared time domain or index maps.
- Historical corrections remain correct and deterministic through a safe rebuild.
- The batch RSI algorithm remains an independent correctness oracle for the incremental implementation.
- ChartModel remains the only semantic source of truth; incremental state and renderer buffers are disposable projections.

## Validation

- Incremental RSI append and replace_last are compared against batch RSI output.
- Tests cover tail append, latest-bar replacement, historical correction, truncation, and journal overflow/rebuild.
- The app tests verify the model-owned RSI output and renderer projections remain synchronized.
- Windows validation on the rebased integration branch includes the complete workspace test suite and Clippy with warnings denied.
