# candela-chart and GPUI adapter boundary

- Status: implemented boundary; feature integration remains in progress
- Original architecture issue: [#120](https://github.com/lucas-manoguerra/candela/issues/120)
- Current documentation reconciliation: [#167](https://github.com/lucas-manoguerra/candela/issues/167)
- Application checkout: `candela`
- Chart library: independent repository `candela-chart`

## Architecture boundary

`candela-chart` remains renderer- and framework-neutral. `candela-app` owns the GPUI adapter and composes the chart library with domain data and desktop input/lifecycle. The dependency direction is one-way:

```text
candela-app
  |-- GPUI shell, panel lifecycle and native input
  |-- app-owned chart projection, interaction state and GPUI renderer
  |-- candela-domain (exact market values and market-bar series)
  |-- candela-storage (application persistence boundaries)
  |-- candela-chart (renderer-neutral chart data, layout, scales,
      interaction contracts, scene builders and primitives)
```

`candela-chart` and `candela-domain` must not depend on GPUI or `candela-app`, and neither library owns desktop lifecycle. The chart crate is consumed as an independently versioned Git dependency declared only by `crates/candela-app/Cargo.toml`; the current pin is `candela-chart` revision `c614cb2caedeacf32595ae22242b02b2a59b3e59`. It is not a workspace member. The GPUI-facing dependency is the separately pinned GPUI Kit facade at `dc8c190254a760486632b5a8f819ae7d9e360c2d`, targeting the official GPUI 0.3.0 runtime. These are distinct dependency decisions and must be updated deliberately.

## Implemented application adapter

The current adapter is a focused module under `crates/candela-app/src/chart/`:

| Module | Responsibility |
| --- | --- |
| `mod.rs` | Keeps the adapter private to the app and exposes the panel and renderer-neutral `RenderScene` to app code. |
| `market_series.rs` | Projects a domain `MarketBarSeries` into `SeriesBuffer<ChartOhlc>`, `SharedTimeDomain` and `SeriesIndexMap`, preserving all four OHLC values and the source time coordinates. |
| `panel.rs` | Composes the workspace panel, layout, `CandlestickSceneBuilder`, app-side state and GPUI pointer/scroll handlers. |
| `gpui_renderer.rs` | Translates renderer-neutral scene commands and primitives into GPUI canvas drawing and text. |
| `viewport.rs` | Owns app-side horizontal time viewport, plot bounds, horizontal pan and zoom state. |
| `price_scale.rs` | Owns app-side price range/scale state and routes plot and price-axis gestures. |
| `crosshair.rs` | Resolves pointer coordinates to shared time and price values and appends crosshair scene commands. |
| `crosshair_price_marker.rs`, `crosshair_time_marker.rs` | Build the app-owned price/time axis annotations for the crosshair. |
| `demo_market_series.rs` | Supplies deterministic synthetic OHLCV bars, including bullish and bearish candles with wicks, for the current panel demonstration. It is not a provider or live feed. |

These modules are application presentation state, not a second source of financial truth. The domain retains instrument identity, timeframe and exact `Price`/`Volume` values. The current projection preserves UTC timestamp nanoseconds, date-only trading-date coordinates, ordering and index correspondence. It projects open, high, low and close from exact domain `Price` values into `candela_chart::values::Ohlc`, performing the explicit lossy `Price::to_f64_lossy` conversion only at this application-owned presentation boundary and validating the chart values as finite. The domain series remains the source of truth; the adapter does not rewrite domain values or perform financial calculations.

The current panel builds a candlestick scene with `CandlestickSceneBuilder` and bullish/bearish `CandlestickStyle` paints from synthetic demonstration data. Candle geometry, price mapping and clipping remain in `candela-chart`; GPUI only renders the resulting scene. The panel does not yet subscribe to the market-data runtime, provider discovery, a live trade stream, or persisted chart-workspace state. A successful candlestick render is therefore not evidence of live market data.

## GPUI renderer contract

`gpui_renderer.rs` consumes `candela_chart::render::RenderScene` and translates its ordered commands. The supported primitive mapping covers rectangles, lines, polylines, polygons, circles and text. The renderer:

- keeps chart coordinates and stroke dimensions in logical pixels and applies the canvas origin when translating points;
- paints commands in the supplied insertion order and does not sort by layer;
- clips painting to the GPUI canvas bounds; the current scene contract does not provide general per-command clipping metadata;
- maps straight sRGBA into GPUI color values without pre-multiplying alpha a second time;
- maps stroke width and the exposed dash/gap pair to GPUI path styling;
- shapes single-line text through GPUI using its system text system, left alignment and a line height of 1.2 times the scene size; embedded line breaks are rejected. The chart text primitive does not carry a font family, weight, alignment, wrapping or shaping result.

Unsupported or invalid drawing operations are surfaced through the renderer's error/logging path rather than silently treated as chart-domain behavior. The adapter does not introduce GPU resource ownership into `candela-chart`.

## Input and interaction ownership

GPUI owns native event delivery and panel invalidation. The app adapter translates those events into chart-library interaction contracts and app-owned viewport/scale state:

- plot dragging supports horizontal time panning, vertical price-range panning and diagonal two-dimensional panning within one captured gesture; direction may change during the gesture;
- dragging the price-axis gutter changes the price range independently;
- wheel/precise-scroll input over the plot navigates the horizontal time viewport; wheel input over the price axis changes the price range;
- the crosshair resolves the pointer against the shared time domain and current price scale, then appends renderer-neutral scene commands and app-owned axis markers;
- ending, cancelling or resizing an active gesture releases its interaction/capture state.

The adapter must not mutate domain observations as a side effect of rendering or input navigation. Layout, viewport, scale, crosshair and scene state are derived presentation state owned by the app panel/adapter.

## Remaining boundaries and work

The initial renderer and demonstration panel are integrated; they are not a complete analysis workstation. The following remain separate implementation tasks and must not be implied by this note:

- replacing the synthetic demonstration source with application-owned market-data selection and a deliberate live/historical data flow;
- additional renderer-neutral series types and configurable series composition beyond the current single-series candlestick demonstration;
- multiple independently configured series, panes and indicator workflows;
- drawing/annotation tools and their application-owned persistence;
- persisted chart layouts, viewport and user interaction state;
- keyboard/touch/accessibility behavior beyond the currently wired pointer and scroll interactions;
- measured rendering optimizations, fine-grained invalidation and cache policy;
- richer typography or reusable scene-level clipping contracts, if a second renderer or frontend demonstrates that these belong in the renderer-neutral chart API.

Any reusable renderer-neutral requirement belongs in `candela-chart` behind a focused API issue. GPUI-specific behavior, native input, text shaping, canvas clipping and desktop lifecycle remain in `candela-app`. Do not move GPUI types, financial calculations or persistence ownership into the chart library.

## Validation guidance

For changes to the adapter, run the locked workspace formatting, lint, check and test commands, plus the GPUI consumer smoke test for the target platform. Record the exact `candela-chart` Git revision, GPUI Kit revision, official GPUI runtime baseline and target platform used. A successful compile alone does not establish runtime support on every desktop backend.
