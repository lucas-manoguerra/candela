# GPUI crosshair axis markers

## Purpose

The chart panel displays the active crosshair's raw price in its price axis and
its exact shared-domain time point in the shared time axis.

## Ownership

- `ChartCrosshairState` remains the owner of the resolved data-domain location.
- The price adapter maps the raw price through the existing `PriceScale` and reuses `PriceAxisMarkerSceneBuilder`.
- The time adapter maps the exact logical index through the existing horizontal viewport and reuses `TimeAxisMarkerSceneBuilder`.
- `candela-chart` owns marker geometry and renderer-neutral scene generation.
- `gpui_renderer` measures text with GPUI text shaping; the panel supplies those measured widths to the app-side marker adapters.

## Initial formatting and appearance

- Price labels use two fractional decimal digits as a deterministic demo default. Instrument-specific precision is a separate future concern.
- Calendar-date points retain their timezone-independent ISO date representation.
- UTC timestamp points retain their ISO-8601 UTC representation with a trailing `Z`; no local timezone or locale is inferred.
- Both axis labels use a neutral slate fill, white text, and a painter layer above pane crosshair strokes. Marker builders receive no line stroke because the pane scene already owns those lines.

## Behavior

- Both labels are emitted only while a validated crosshair location is active.
- The price label is anchored to the same raw price used by the horizontal pane line; the time label is anchored to the exact shared-domain logical index used by the vertical pane line.
- Actual GPUI-shaped text widths are supplied to the marker builders.
- Existing marker builder validation/clamping and transactional scene append behavior remain authoritative.

## Non-goals

Tick generation, tick-label collision avoidance/suppression, locale or timezone settings, instrument-specific price precision, magnet snapping, tooltips, OHLC panels, and changes to renderer-independent chart engine contracts.
