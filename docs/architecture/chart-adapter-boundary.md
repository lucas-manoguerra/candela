# candela-chart and GPUI adapter boundary

- Status: Proposed
- Related issue: [#120](https://github.com/lucas-manoguerra/candela/issues/120)
- Scope: architecture boundary only; no widget or provider implementation

## Decision proposal

Keep `candela-chart` renderer- and framework-neutral. The desktop application owns the adapter that translates chart scenes into GPUI drawing operations.

The dependency direction is one-way:

```text
candela-app
  ├── GPUI shell, windows, input and lifecycle
  ├── chart adapter (GPUI-specific)
  ├── candela-domain
  ├── candela-storage
  └── candela-chart
        └── renderer-neutral chart model, layout, scales and scenes
```

Neither `candela-chart` nor `candela-domain` may depend on GPUI, `candela-app`, or desktop lifecycle types. The adapter belongs inside `crates/candela-app`; it should initially be a focused module (for example, `src/chart/`) rather than a new workspace crate. A separate crate is only justified if another frontend needs to reuse the adapter-independent orchestration.

## Dependency placement

Declare `candela-chart` as a dependency of `crates/candela-app/Cargo.toml`, not as a dependency of `candela-domain`, `candela-storage`, or the chart crate itself. Because the chart project is a separate repository, local development may use a path override outside committed manifests; the committed application dependency should use a reviewed, immutable Git revision until the chart library has a published release policy.

Do not add `candela-chart` as a member of this workspace. Its independent repository and release lifecycle are intentional. Do not change the root workspace dependency table merely to expose it to unrelated crates.

The current `candela-app` manifest does not yet declare `candela-chart`. The current app shell contains placeholder workspace panels; the chart panel is not an implemented chart widget.

## Public chart API and translation

The current `candela-chart` public crate surface exports modules for `data`, `layout`, `scale`, `time`, `values`, `render`, `interaction`, and `drawing`.

The adapter should consume these public contracts rather than recreate their calculations:

- Data: `SeriesBuffer<T>`, `Observation<T>`, `SharedTimeDomain`, and `SeriesIndexMap` represent ordered observations and their shared time coordinates. Rebuild index maps when either the series or shared domain changes.
- Layout: `ChartLayout::compute` and `PaneLayout` provide chart-local logical-pixel bounds for panes, plots, and axes. Recompute layout when the GPUI content bounds or layout options change.
- Scales and viewport: use `HorizontalScaleTransform`, `PriceScale`, `PriceTransform`, `TimeScale`, and viewport APIs for chart coordinate calculations. Do not duplicate scale math in the GPUI adapter.
- Scene: scene builders produce a `RenderScene` containing ordered `SceneCommand` values and renderer-neutral `Primitive` variants. The adapter translates each command in painter order, preserving its layer and insertion order. If layer sorting is required, call the chart scene's stable `sort_by_layer` deliberately before translation.
- Styles: map `Color` as non-premultiplied sRGBA, `Stroke` width and pattern as logical-pixel styling, and the exposed dash/gap pair to the GPUI path API. Map points and rectangles without changing their chart-local logical-pixel coordinate system.
- Interaction and drawings: chart-side controllers and routers resolve chart semantics; the GPUI view owns native pointer, wheel, keyboard, focus, and capture events and forwards normalized input to chart APIs. Persist drawing state through application-owned persistence, not through GPUI objects in the chart crate.

The scene's current primitive set is `Rectangle`, `Line`, `Polyline`, `Polygon`, `Circle`, and `Text`. `RenderScene::push` validates primitives and preserves insertion order; layer sorting is explicit and stable. The scene owns no GPU resources and does not perform text shaping.

## Ownership and update flow

1. The application/domain layer owns instrument identity, exact financial values, selected timeframe, and application workflows.
2. The chart adapter owns the chart-facing projection of those values, the shared time domain, per-series buffers/index maps, chart layout, viewport, and current scene. These are derived presentation state, not a second source of financial truth.
3. On data or viewport changes, the adapter updates or rebuilds the affected chart structures, computes layout/scales, invokes the relevant scene builders, and produces a new scene.
4. The GPUI view translates the scene during rendering. It must not mutate domain data or chart state as a side effect of painting.
5. Input events flow from GPUI to the adapter/controller, which invokes chart interaction APIs and updates the view when the resulting state changes.
6. Resize invalidates layout and scene geometry. Data changes invalidate affected series mappings/ranges and scene output. Style/theme changes invalidate scene styling or only the renderer cache as appropriate. Cache keys and fine-grained invalidation should be introduced only after profiling.

The domain stores prices and volumes as exact decimal values. The chart library's numeric chart values use validated `f64`-oriented types. Any lossy conversion must happen explicitly at the chart presentation boundary (for example, through the domain's named `to_f64_lossy` conversion), never in financial calculations, persistence, or provider normalization.

## Renderer translation rules

- Treat chart coordinates as logical pixels, not physical framebuffer pixels. Let GPUI handle device scale conversion.
- Preserve primitive order within each layer. Do not reorder translucent fills, outlines, or labels for batching unless equivalence is proven.
- Apply clipping at the appropriate pane/plot boundary in the GPUI drawing context. Builders that already clip their own geometry do not imply that every primitive in every scene is globally clipped.
- Preserve alpha semantics; convert straight sRGBA to the representation expected by GPUI exactly once.
- Preserve stroke width and dash/gap lengths in logical pixels.
- Text currently carries origin, content, size, and color, but no font family, weight, alignment, wrapping, or shaping result. The first adapter must define a deterministic default mapping. Rich typography or text measurement requirements should become explicit chart API contracts rather than hidden GPUI dependencies.
- Unsupported primitives or styles must be handled explicitly (a clear adapter error or a documented fallback), not silently dropped.

## Current integration constraints and open gaps

- The current app shell is a GPUI-based composition root with placeholder panels; no chart dependency or chart adapter exists yet.
- The current app manifest selects `gpui-kit` from a pinned Git revision. ADR-0002 says the target is the official `gpui = "=0.3.0"` package. Resolve this distribution/version-policy mismatch in a separate decision before implementing renderer calls; do not infer API compatibility between the fork and official package.
- `candela-chart` is an unpublished, independent crate at version `0.1.0`. Pin an immutable revision in the app dependency and update it deliberately.
- The scene API has no renderer callback, GPU resource lifecycle, font metrics, text alignment, or general scene-level clip metadata. Those concerns belong in the app adapter unless a reusable renderer-neutral contract is required by more than one frontend.
- The current `candela-chart` main branch may not yet contain work that remains in open pull requests. In particular, the Baseline Series builder is proposed in its own stacked PR and must be treated as unavailable to the app until its contract and implementation are integrated.

## Follow-up work (separate issues)

1. **Resolve GPUI distribution policy.** Reconcile the app's pinned `gpui-kit` dependency with ADR-0002's official-package decision; verify the chosen version against the existing shell and supported platforms.
2. **Add the chart dependency.** Pin the reviewed `candela-chart` revision in `candela-app` and compile a minimal import-only integration. Keep ownership in `crates/candela-app/Cargo.toml`.
3. **Implement scene translation.** Add a GPUI-specific renderer under `crates/candela-app/src/chart/`; test every primitive, alpha, dash pattern, painter order, clipping, and resize behavior.
4. **Connect chart state and input.** Integrate series/domain/index-map lifecycle, viewport/layout invalidation, and GPUI input routing in the chart panel. Keep this separate from the first renderer proof.
5. **Define typography and unsupported-feature contracts.** Create chart-library issues for any reusable text or clipping semantics; do not add GPUI types to `candela-chart`.

## Validation for implementation issues

For each implementation PR, run the workspace's locked formatting, lint, check, and test commands, plus a targeted GPUI smoke test for the platform/backend actually exercised. Record the exact GPUI package/revision and target platform in CI or PR notes. A successful compile alone does not establish runtime support on every desktop backend.
