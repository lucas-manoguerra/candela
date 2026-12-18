# ADR-0077: ChartModel owns GPUI chart workspace state

- Status: Accepted
- Date: 2026-12-18
- Issue: #192

## Context

The GPUI chart workspace needs to render market series, indicators, panes, price scales, visibility, and viewport-dependent geometry. Maintaining a second application-owned representation of those semantics creates two sources of truth: model changes can be missed by the renderer, and interaction handlers can mutate state that the chart model does not own.

The chart engine already provides a semantic ChartModel with pane membership, independent price scales, series ownership, autoscaling, and layout computation. GPUI is a host renderer and input adapter; it should not recreate these domain and layout responsibilities.

Rendering also needs efficient renderer-facing buffers and index maps. Rebuilding those projections during every paint would make the rendering path proportional to the full history even when the underlying series has not changed.

## Decision

### 1. ChartModel is the semantic source of truth

ChartModel owns:

- OHLC and scalar indicator series and their data revisions;
- series visibility and pane membership;
- pane specifications and layout;
- independent price scales and autoscale state;
- the model-level time domain and its relationships to series.

GPUI event handlers and controls must express semantic changes through ChartModel APIs. They must not maintain parallel copies of pane specifications, scale ranges, series visibility, or indicator data.

### 2. Layout is derived from the model

The workspace obtains pane geometry from ChartModel's layout computation. Hit testing, divider interaction, renderer composition, and scale gestures consume that same geometry.

The application may retain transient pointer capture and gesture state because those represent host interaction lifecycles, not chart semantics. Such state must be cancelled when its owning geometry or lifecycle becomes invalid.

### 3. Renderer projections are revision-keyed caches

GPUI may retain renderer-facing SeriesBuffer and SeriesIndexMap snapshots as derived caches. Each cache is keyed by the relevant model data revision and shared time-domain revision.

Caches are refreshed only when the corresponding model data changes. Paint must not clone or reproject the complete time domain and series history on unchanged frames.

Incremental updates may extend these caches for validated tail appends. Historical corrections, truncations, full replacements, or journal overflow must use a safe full rebuild.

### 4. Price scales are independent model entities

Each pane's series are associated with their own model-owned price scale. The RSI pane uses its own fixed 0–100 scale; the market pane uses its visible-series autoscale coordinator.

A gesture over one pane must not mutate another pane's price range unless the interaction explicitly targets a shared time viewport. Horizontal time navigation may be shared while vertical price navigation remains scale-specific.

### 5. GPUI remains an adapter

The GPUI layer is responsible for:

- translating native pointer and scroll events into engine input events;
- composing engine render scenes into native drawing primitives;
- measuring text using the host font system;
- managing transient focus, capture, and lifecycle state;
- exposing user controls that invoke ChartModel operations.

It must not duplicate engine autoscale, pane-layout, series-ownership, or scale-state logic.

## Consequences

- There is one authoritative state graph for chart semantics and layout.
- Adding indicators or panes does not require maintaining a parallel GPUI layout model.
- Independent price scales remain independently testable and independently interactive.
- Renderer caches remain efficient without weakening ChartModel ownership.
- Host-specific interaction state remains local to GPUI, but its lifetime is bounded by model geometry and pointer lifecycle.
- Future rendering backends can consume the same ChartModel and engine-generated scene without reimplementing workspace semantics.

## Validation

- ChartModel owns market and indicator series, pane membership, visibility, and independent price scales.
- GPUI layout is derived from ChartModel's pane layout.
- Autoscaling is coordinated per price scale and reuses unchanged inputs.
- Renderer-facing series buffers and index maps are revision-keyed.
- Tests cover model-owned series, pane assignment, visibility invalidation, independent scales, autoscale cache reuse/reset, renderer cache refresh, and rendered geometry.
- Local Windows validation after rebasing onto main: 94 candela-app tests passed; Clippy with all targets and all features and warnings denied passed; formatting and diff checks passed.
