# GPUI crosshair adapter

## Responsibility

The Candela GPUI chart panel owns pointer event routing and the adapter that
resolves pointer positions into the public, renderer-independent crosshair
contracts provided by `candela-chart`.

## Pointer mapping

For a pointer inside the current plot rectangle:

1. Convert the global pointer position to plot-local pixel coordinates.
2. Use `TimeScale` over the current shared time domain and horizontal viewport
   to resolve the pointer's x coordinate to a discrete logical index.
3. Resolve that index to its exact `CrosshairPosition` in the shared domain.
4. Convert the plot-local y coordinate through the current `PriceScale` and
   series `PriceTransform` into a raw finite price.
5. Store the result as a `CrosshairLocation` in `CrosshairState`.

Invalid mappings and pointer exit clear the active location. Pointer hover does
not mutate the time viewport, price scale, or source observations.

## Rendering

The adapter maps the stored logical index and raw price back through the same
viewport and price scale, then delegates line geometry to
`CrosshairSceneBuilder`. The builder owns plot clipping and emits neutral scene
primitives. The app selects the crosshair painter layer and stroke appearance.

## Gesture ownership

Crosshair hover is updated only when no left-button drag is active. Existing
horizontal pan and vertical price-scale drag arbitration remains owned by the
existing app adapters. Pointer exit clears crosshair state and preserves the
existing gesture cancellation behavior.

## Non-goals

Magnet/MagnetOhlc candidate search, axis labels, text measurement, tooltips,
OHLC panels, multi-pane synchronization, keyboard controls, and user settings
are not implemented by this adapter.
