//! App-owned vertical price-scale state and chart gesture arbitration.

use candela_chart::scale::{
    ChartPanInputEvent, ChartPanInputRouter, ChartPointerPosition, PriceCoordinate, PriceScale,
    PriceScaleInputEvent, PriceScaleInputRouter, PriceScaleInputTarget, PriceScaleMode,
    PriceScaleOptions, PriceScaleState, ScreenCoordinate,
};

use super::viewport::{ChartViewportState, PlotBounds};

const POINTER_ID: u64 = 1;
const DRAG_START_THRESHOLD: f64 = 3.0;

#[derive(Clone, Copy, Debug)]
enum DragState {
    Pending {
        start_x: f64,
        start_y: f64,
        vertical_enabled: bool,
    },
    PlotPan {
        vertical_enabled: bool,
    },
    AxisScale,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ChartScrollInput {
    x: f64,
    y: f64,
    delta_x: f64,
    delta_y: f64,
    precise: bool,
}

impl ChartScrollInput {
    pub(crate) const fn new(x: f64, y: f64, delta_x: f64, delta_y: f64, precise: bool) -> Self {
        Self {
            x,
            y,
            delta_x,
            delta_y,
            precise,
        }
    }
}

/// Coordinates app hit-testing and gestures against a chart-owned price scale.
#[derive(Debug)]
pub(crate) struct ChartPriceScaleState {
    router: PriceScaleInputRouter,
    plot_router: ChartPanInputRouter,
    plot_bounds: Option<PlotBounds>,
    axis_bounds: Option<PlotBounds>,
    secondary_plot_bounds: Option<PlotBounds>,
    divider_geometry: Option<(f64, f64, f64)>,
    scale: Option<PriceScale>,
    drag: Option<DragState>,
}

impl Default for ChartPriceScaleState {
    fn default() -> Self {
        Self {
            router: PriceScaleInputRouter::new(),
            plot_router: ChartPanInputRouter::new(),
            plot_bounds: None,
            axis_bounds: None,
            secondary_plot_bounds: None,
            divider_geometry: None,
            scale: None,
            drag: None,
        }
    }
}

impl ChartPriceScaleState {
    /// Refreshes hit regions and scale geometry after the panel is laid out.
    pub(crate) fn update_geometry(
        &mut self,
        plot_bounds: PlotBounds,
        axis_bounds: PlotBounds,
        price_state: &PriceScaleState,
    ) -> bool {
        if !valid_bounds(plot_bounds) || !valid_axis_bounds(axis_bounds) {
            return false;
        }
        let Some(range) = price_state.range() else {
            return false;
        };
        let Ok(scale) = PriceScale::new(
            plot_bounds.height,
            range,
            PriceScaleOptions::new(PriceScaleMode::Normal),
        ) else {
            return false;
        };
        self.plot_bounds = Some(plot_bounds);
        self.axis_bounds = Some(axis_bounds);
        self.scale = Some(scale);
        true
    }

    pub(crate) fn update_secondary_geometry(&mut self, bounds: Option<PlotBounds>) -> bool {
        if bounds.is_some_and(|bounds| !valid_bounds(bounds)) {
            return false;
        }
        if self.secondary_plot_bounds != bounds {
            self.secondary_plot_bounds = bounds;
        }
        true
    }

    pub(crate) fn has_active_drag(&self) -> bool {
        self.drag.is_some()
    }

    pub(crate) fn geometry_changed(
        &self,
        plot_bounds: PlotBounds,
        axis_bounds: PlotBounds,
    ) -> bool {
        self.plot_bounds
            .is_none_or(|previous| previous != plot_bounds)
            || self
                .axis_bounds
                .is_none_or(|previous| previous != axis_bounds)
    }

    pub(crate) fn secondary_geometry_changed(&self, bounds: Option<PlotBounds>) -> bool {
        self.secondary_plot_bounds != bounds
    }

    pub(crate) fn update_divider_geometry(&mut self, upper: PlotBounds, lower: PlotBounds) -> bool {
        if !valid_bounds(upper) || !valid_bounds(lower) {
            return false;
        }
        let upper_bottom = upper.y + upper.height;
        let lower_top = lower.y;
        let geometry = ((upper_bottom + lower_top) * 0.5, upper.height, lower.height);
        self.divider_geometry = Some(geometry);
        true
    }

    pub(crate) fn divider_geometry(&self) -> Option<(f64, f64, f64)> {
        self.divider_geometry
    }

    pub(crate) fn scale(&self) -> Option<PriceScale> {
        self.scale
    }

    /// Starts an axis-scale gesture or a pane-aware plot drag candidate.
    pub(crate) fn begin_drag(&mut self, x: f64, y: f64, price_state: &mut PriceScaleState) -> bool {
        if self.axis_bounds.is_some_and(|bounds| bounds.contains(x, y)) {
            if self.route_pointer(
                price_state,
                PriceScaleInputEvent::PointerDown {
                    pointer_id: POINTER_ID,
                    target: PriceScaleInputTarget::Axis,
                    coordinate: self.coordinate(y),
                },
            ) {
                self.drag = Some(DragState::AxisScale);
                return true;
            }
            return false;
        }
        if self.plot_bounds.is_some_and(|bounds| bounds.contains(x, y)) {
            self.drag = Some(DragState::Pending {
                start_x: x,
                start_y: y,
                vertical_enabled: true,
            });
            return true;
        }
        if self
            .secondary_plot_bounds
            .is_some_and(|bounds| bounds.contains(x, y))
        {
            self.drag = Some(DragState::Pending {
                start_x: x,
                start_y: y,
                vertical_enabled: false,
            });
            return true;
        }
        false
    }

    /// Applies chart-body movement through one core pointer capture and publishes both snapshots.
    pub(crate) fn drag_to(
        &mut self,
        x: f64,
        y: f64,
        viewport: &mut ChartViewportState,
        price_state: &mut PriceScaleState,
    ) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        match self.drag {
            Some(DragState::Pending {
                start_x,
                start_y,
                vertical_enabled,
            }) => {
                if (x - start_x).abs().max((y - start_y).abs()) < DRAG_START_THRESHOLD {
                    return false;
                }
                if vertical_enabled {
                    let Some(position) = self.pointer_position(start_x, start_y) else {
                        self.drag = None;
                        return false;
                    };
                    if !self.route_plot_pointer(
                        viewport,
                        price_state,
                        ChartPanInputEvent::PointerDown {
                            pointer_id: POINTER_ID,
                            position,
                        },
                    ) {
                        self.drag = None;
                        return false;
                    }
                } else if !viewport.begin_drag_from_plot(start_x) {
                    self.drag = None;
                    return false;
                }
                self.drag = Some(DragState::PlotPan { vertical_enabled });
                self.update_plot_pan(x, y, vertical_enabled, viewport, price_state)
            }
            Some(DragState::PlotPan { vertical_enabled }) => {
                self.update_plot_pan(x, y, vertical_enabled, viewport, price_state)
            }
            Some(DragState::AxisScale) => self.route_pointer(
                price_state,
                PriceScaleInputEvent::PointerMove {
                    pointer_id: POINTER_ID,
                    coordinate: self.coordinate(y),
                },
            ),
            None => false,
        }
    }

    fn update_plot_pan(
        &mut self,
        x: f64,
        y: f64,
        vertical_enabled: bool,
        viewport: &mut ChartViewportState,
        price_state: &mut PriceScaleState,
    ) -> bool {
        if vertical_enabled {
            let Some(position) = self.pointer_position(x, y) else {
                return false;
            };
            self.route_plot_pointer(
                viewport,
                price_state,
                ChartPanInputEvent::PointerMove {
                    pointer_id: POINTER_ID,
                    position,
                },
            )
        } else {
            viewport.drag_to(x)
        }
    }

    /// Ends both dimensions of an active plot pan, or the independent axis-scale gesture.
    pub(crate) fn end_drag(
        &mut self,
        viewport: &mut ChartViewportState,
        price_state: &mut PriceScaleState,
    ) {
        match self.drag.take() {
            Some(DragState::PlotPan {
                vertical_enabled: true,
            }) => {
                self.route_plot_pointer(
                    viewport,
                    price_state,
                    ChartPanInputEvent::PointerUp {
                        pointer_id: POINTER_ID,
                    },
                );
            }
            Some(DragState::PlotPan {
                vertical_enabled: false,
            }) => viewport.end_drag(),
            Some(DragState::AxisScale) => {
                self.route_pointer(
                    price_state,
                    PriceScaleInputEvent::PointerUp {
                        pointer_id: POINTER_ID,
                    },
                );
            }
            Some(DragState::Pending { .. }) | None => {}
        }
    }

    /// Cancels active gestures and releases both core and app-owned pointer state.
    pub(crate) fn cancel_drag(
        &mut self,
        viewport: &mut ChartViewportState,
        price_state: &mut PriceScaleState,
    ) {
        let active = self.drag.take();
        if matches!(active, Some(DragState::PlotPan { .. })) {
            viewport.end_drag();
        }
        self.plot_router.cancel(price_state);
        self.router.cancel(price_state);
    }

    /// Routes wheel input to the vertical axis gutter or existing horizontal plot navigation.
    pub(crate) fn scroll(
        &mut self,
        input: ChartScrollInput,
        viewport: &mut ChartViewportState,
        price_state: &mut PriceScaleState,
    ) -> bool {
        let ChartScrollInput {
            x,
            y,
            delta_x,
            delta_y,
            precise,
        } = input;
        if self.axis_bounds.is_some_and(|bounds| bounds.contains(x, y)) {
            return self.route_pointer(
                price_state,
                PriceScaleInputEvent::Wheel {
                    target: PriceScaleInputTarget::Axis,
                    coordinate: self.coordinate(y),
                    delta_y,
                },
            );
        }
        if self.plot_bounds.is_some_and(|bounds| bounds.contains(x, y)) {
            let horizontal_changed = viewport.scroll(x, y, delta_x, delta_y, precise);
            let vertical_changed = precise
                && delta_x.abs() > f64::EPSILON
                && delta_y.abs() > f64::EPSILON
                && self.pan_price_by_pixels(y, delta_y, price_state);
            return horizontal_changed || vertical_changed;
        }
        if self
            .secondary_plot_bounds
            .is_some_and(|bounds| bounds.contains(x, y))
        {
            return viewport.scroll_from_plot(x, delta_x, delta_y, precise);
        }
        false
    }

    /// Applies the vertical component of a diagonal precise-scroll event.
    ///
    /// Vertical-only precise scrolling retains the existing time-pan convention; price
    /// navigation is additionally applied when the event carries both axis deltas.
    fn pan_price_by_pixels(
        &mut self,
        global_y: f64,
        delta_y: f64,
        price_state: &mut PriceScaleState,
    ) -> bool {
        if !delta_y.is_finite() {
            return false;
        }
        let start = self.coordinate(global_y);
        if !self.route_pointer(
            price_state,
            PriceScaleInputEvent::PointerDown {
                pointer_id: POINTER_ID,
                target: PriceScaleInputTarget::Body,
                coordinate: start,
            },
        ) {
            return false;
        }
        let moved = self.route_pointer(
            price_state,
            PriceScaleInputEvent::PointerMove {
                pointer_id: POINTER_ID,
                coordinate: self.coordinate(global_y + delta_y),
            },
        );
        self.route_pointer(
            price_state,
            PriceScaleInputEvent::PointerUp {
                pointer_id: POINTER_ID,
            },
        );
        moved
    }

    fn pointer_position(&self, global_x: f64, global_y: f64) -> Option<ChartPointerPosition> {
        let bounds = self.plot_bounds?;
        Some(ChartPointerPosition {
            x: ScreenCoordinate::new(global_x - bounds.x).ok()?,
            y: PriceCoordinate::new(global_y - bounds.y).ok()?,
        })
    }

    fn route_plot_pointer(
        &mut self,
        viewport: &mut ChartViewportState,
        price_state: &mut PriceScaleState,
        event: ChartPanInputEvent,
    ) -> bool {
        let (Some(viewport_snapshot), Some(scale)) = (viewport.viewport(), self.scale) else {
            self.plot_router.cancel(price_state);
            return false;
        };
        let Ok(outcome) = self
            .plot_router
            .route(&viewport_snapshot, price_state, &scale, event)
        else {
            self.plot_router.cancel(price_state);
            self.drag = None;
            return false;
        };
        let next_scale = outcome.price_range().and_then(|range| {
            PriceScale::new(
                scale.height(),
                range,
                PriceScaleOptions::new(PriceScaleMode::Normal),
            )
            .ok()
        });
        if outcome.price_range().is_some() && next_scale.is_none() {
            self.plot_router.cancel(price_state);
            self.drag = None;
            return false;
        }
        if let Some(next_viewport) = outcome.viewport()
            && !viewport.apply_pan_snapshot(next_viewport)
        {
            self.plot_router.cancel(price_state);
            self.drag = None;
            return false;
        }
        if let Some(next_scale) = next_scale {
            self.scale = Some(next_scale);
        }
        outcome.is_consumed()
    }

    fn coordinate(&self, global_y: f64) -> PriceCoordinate {
        let local_y = self
            .plot_bounds
            .map_or(f64::NAN, |bounds| global_y - bounds.y);
        PriceCoordinate::new(local_y).expect("pointer coordinates are finite after hit testing")
    }

    fn route_pointer(
        &mut self,
        price_state: &mut PriceScaleState,
        event: PriceScaleInputEvent,
    ) -> bool {
        let Some(scale) = self.scale else {
            return false;
        };
        let Ok(outcome) = self.router.route(price_state, &scale, event) else {
            return false;
        };
        if let Some(range) = outcome.range() {
            self.scale = PriceScale::new(
                scale.height(),
                range,
                PriceScaleOptions::new(PriceScaleMode::Normal),
            )
            .ok();
        }
        outcome.range().is_some() || outcome.is_consumed()
    }
}

fn valid_bounds(bounds: PlotBounds) -> bool {
    bounds.x.is_finite()
        && bounds.y.is_finite()
        && bounds.width.is_finite()
        && bounds.height.is_finite()
        && bounds.width > 0.0
        && bounds.height > 0.0
}

fn valid_axis_bounds(bounds: PlotBounds) -> bool {
    bounds.x.is_finite()
        && bounds.y.is_finite()
        && bounds.width.is_finite()
        && bounds.height.is_finite()
        && bounds.width >= 0.0
        && bounds.height > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::viewport::PlotBounds;

    fn bounds() -> (PlotBounds, PlotBounds) {
        (
            PlotBounds {
                x: 100.0,
                y: 40.0,
                width: 600.0,
                height: 300.0,
            },
            PlotBounds {
                x: 700.0,
                y: 40.0,
                width: 48.0,
                height: 300.0,
            },
        )
    }

    fn setup() -> (ChartPriceScaleState, PriceScaleState, ChartViewportState) {
        let mut price = ChartPriceScaleState::default();
        let mut price_state = PriceScaleState::new();
        price_state
            .set_manual_range(candela_chart::scale::PriceScaleRange::new(35.0, 75.0).unwrap());
        let mut horizontal = ChartViewportState::default();
        let (plot, axis) = bounds();
        assert!(price.update_geometry(plot, axis, &price_state));
        assert!(horizontal.update_plot(plot, candela_chart::data::LogicalIndex::new(8)));
        (price, price_state, horizontal)
    }

    fn close(left: f64, right: f64) {
        assert!((left - right).abs() < 1e-7, "{left} != {right}");
    }

    #[test]
    fn diagonal_plot_drag_pans_time_and_price_ranges_together() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.begin_drag(300.0, 120.0, &mut price_state));
        assert!(price.drag_to(340.0, 150.0, &mut horizontal, &mut price_state));
        assert_ne!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            before_time
        );
        assert_ne!(price_state.range(), Some(before_price));
        price.end_drag(&mut horizontal, &mut price_state);
        assert!(!price_state.is_interacting());
    }

    #[test]
    fn horizontal_only_plot_drag_changes_time_without_changing_prices() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.begin_drag(300.0, 120.0, &mut price_state));
        assert!(price.drag_to(340.0, 120.0, &mut horizontal, &mut price_state));
        assert_ne!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            before_time
        );
        assert_eq!(price_state.range(), Some(before_price));
        price.end_drag(&mut horizontal, &mut price_state);
    }

    #[test]
    fn vertical_only_plot_drag_changes_prices_without_changing_time() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.begin_drag(300.0, 120.0, &mut price_state));
        assert!(price.drag_to(300.0, 150.0, &mut horizontal, &mut price_state));
        assert_ne!(price_state.range(), Some(before_price));
        assert_eq!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            before_time
        );
        price.end_drag(&mut horizontal, &mut price_state);
        assert!(!price_state.is_interacting());
    }

    #[test]
    fn plot_drag_can_change_direction_without_locking_to_an_axis() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.begin_drag(300.0, 120.0, &mut price_state));
        assert!(price.drag_to(330.0, 145.0, &mut horizontal, &mut price_state));
        assert!(price.drag_to(315.0, 130.0, &mut horizontal, &mut price_state));
        assert!(price.drag_to(350.0, 165.0, &mut horizontal, &mut price_state));

        assert_ne!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            before_time
        );
        assert_ne!(price_state.range(), Some(before_price));
        price.end_drag(&mut horizontal, &mut price_state);
    }

    #[test]
    fn cancelling_plot_pan_releases_both_horizontal_and_vertical_gestures() {
        let (mut price, mut price_state, mut horizontal) = setup();
        assert!(price.begin_drag(300.0, 120.0, &mut price_state));
        assert!(price.drag_to(330.0, 145.0, &mut horizontal, &mut price_state));
        assert!(price.plot_router.has_pointer_capture());

        price.cancel_drag(&mut horizontal, &mut price_state);

        assert!(!price_state.is_interacting());
        assert!(!price.plot_router.has_pointer_capture());
        assert!(!horizontal.drag_to(350.0));
        assert!(!price.drag_to(350.0, 165.0, &mut horizontal, &mut price_state));
    }

    #[test]
    fn resizing_plot_geometry_cancels_both_pan_dimensions() {
        let (mut price, mut price_state, mut horizontal) = setup();
        assert!(price.begin_drag(300.0, 120.0, &mut price_state));
        assert!(price.drag_to(330.0, 145.0, &mut horizontal, &mut price_state));
        assert!(price.plot_router.has_pointer_capture());

        let (mut plot, mut axis) = bounds();
        plot.width += 40.0;
        axis.x += 40.0;
        assert!(horizontal.update_plot(plot, candela_chart::data::LogicalIndex::new(8)));
        if price.geometry_changed(plot, axis) {
            price.cancel_drag(&mut horizontal, &mut price_state);
        }
        assert!(price.update_geometry(plot, axis, &price_state));

        assert!(!price_state.is_interacting());
        assert!(!price.plot_router.has_pointer_capture());
        assert!(!horizontal.drag_to(350.0));
        assert!(!price.drag_to(350.0, 165.0, &mut horizontal, &mut price_state));
    }

    #[test]
    fn price_axis_drag_scales_and_axis_wheel_zoom_preserves_pointer_anchor() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let scale_before = price.scale().unwrap();
        assert!(price.begin_drag(720.0, 160.0, &mut price_state));
        assert!(price.drag_to(720.0, 145.0, &mut horizontal, &mut price_state));
        price.end_drag(&mut horizontal, &mut price_state);
        assert!(price.update_geometry(bounds().0, bounds().1, &price_state));
        assert!(price.scale().unwrap().range().span() < scale_before.range().span());

        let current = price.scale().unwrap();
        let wheel_anchor = PriceCoordinate::new(140.0).unwrap();
        let logical_before = current
            .coordinate_to_price(
                wheel_anchor,
                &candela_chart::scale::PriceTransform::normal(),
            )
            .unwrap();
        assert!(price.scroll(
            ChartScrollInput::new(720.0, 180.0, 0.0, -80.0, false),
            &mut horizontal,
            &mut price_state
        ));
        assert!(price.update_geometry(bounds().0, bounds().1, &price_state));
        let next = price.scale().unwrap();
        let logical_after = next
            .coordinate_to_price(
                wheel_anchor,
                &candela_chart::scale::PriceTransform::normal(),
            )
            .unwrap();
        close(logical_before, logical_after);
    }

    #[test]
    fn axis_wheel_changes_only_prices_and_plot_wheel_changes_only_time() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let initial_price = price.scale().unwrap().range();
        let initial_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.scroll(
            ChartScrollInput::new(720.0, 180.0, 0.0, -80.0, false),
            &mut horizontal,
            &mut price_state
        ));
        assert_ne!(price_state.range(), Some(initial_price));
        assert_eq!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            initial_time
        );
        assert!(price.update_geometry(bounds().0, bounds().1, &price_state));

        let after_axis_price = price_state.range();
        assert!(price.scroll(
            ChartScrollInput::new(300.0, 180.0, 0.0, 24.0, true),
            &mut horizontal,
            &mut price_state
        ));
        assert_eq!(price_state.range(), after_axis_price);
        assert_ne!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            initial_time
        );
    }

    #[test]
    fn diagonal_precise_plot_scroll_pans_time_and_prices_together() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.scroll(
            ChartScrollInput::new(300.0, 120.0, 18.0, 24.0, true),
            &mut horizontal,
            &mut price_state
        ));

        assert_ne!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            before_time
        );
        assert_ne!(price_state.range(), Some(before_price));
        assert!(!price.router.has_pointer_capture());
        assert!(!price_state.is_interacting());
    }

    #[test]
    fn horizontal_precise_plot_scroll_does_not_change_prices() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.scroll(
            ChartScrollInput::new(300.0, 120.0, 18.0, 0.0, true),
            &mut horizontal,
            &mut price_state
        ));

        assert_ne!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            before_time
        );
        assert_eq!(price_state.range(), Some(before_price));
        assert!(!price.router.has_pointer_capture());
    }

    #[test]
    fn axis_and_plot_hit_regions_are_isolated() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before = price.scale().unwrap().range();

        assert!(!price.begin_drag(760.0, 180.0, &mut price_state));
        assert!(!price.scroll(
            ChartScrollInput::new(760.0, 180.0, 0.0, 20.0, true),
            &mut horizontal,
            &mut price_state
        ));
        assert_eq!(price.scale().unwrap().range(), before);
    }

    #[test]
    fn invalid_geometry_is_rejected_without_replacing_the_active_scale() {
        let (mut price, price_state, _) = setup();
        let before = price.scale();
        assert!(!price.update_geometry(
            PlotBounds {
                x: 0.0,
                y: 0.0,
                width: f64::NAN,
                height: 100.0
            },
            PlotBounds {
                x: 100.0,
                y: 0.0,
                width: 48.0,
                height: 100.0
            },
            &price_state
        ));
        assert_eq!(price.scale(), before);
    }

    #[test]
    fn invalid_pointer_and_wheel_inputs_do_not_corrupt_price_state() {
        let (mut price, mut price_state, mut horizontal) = setup();
        let before = price_state.range();

        assert!(price.begin_drag(720.0, 120.0, &mut price_state));
        assert!(!price.drag_to(720.0, f64::NAN, &mut horizontal, &mut price_state));
        price.cancel_drag(&mut horizontal, &mut price_state);
        assert!(!price.scroll(
            ChartScrollInput::new(720.0, 120.0, 0.0, f64::NAN, false),
            &mut horizontal,
            &mut price_state
        ));
        assert_eq!(price_state.range(), before);
    }

    #[test]
    fn cancelling_a_vertical_drag_releases_the_router_capture() {
        let (mut price, mut price_state, mut horizontal) = setup();
        assert!(price.begin_drag(720.0, 120.0, &mut price_state));
        assert!(price_state.is_interacting());
        price.cancel_drag(&mut horizontal, &mut price_state);
        assert!(!price_state.is_interacting());
        assert!(!price.router.has_pointer_capture());
    }

    fn setup_with_secondary_plot() -> (ChartPriceScaleState, PriceScaleState, ChartViewportState) {
        let (mut price, price_state, horizontal) = setup();
        assert!(price.update_secondary_geometry(Some(PlotBounds {
            x: 100.0,
            y: 360.0,
            width: 600.0,
            height: 90.0,
        })));
        (price, price_state, horizontal)
    }

    #[test]
    fn secondary_plot_drag_pans_time_without_mutating_price_scale() {
        let (mut price, mut price_state, mut horizontal) = setup_with_secondary_plot();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap().visible_range().unwrap();

        assert!(price.begin_drag(300.0, 400.0, &mut price_state));
        assert!(price.drag_to(340.0, 430.0, &mut horizontal, &mut price_state));
        assert_ne!(
            horizontal.viewport().unwrap().visible_range().unwrap(),
            before_time
        );
        assert_eq!(price.scale().unwrap().range(), before_price);
        assert!(!price.router.has_pointer_capture());
        assert!(!price_state.is_interacting());

        price.end_drag(&mut horizontal, &mut price_state);
        assert!(!horizontal.drag_to(360.0));
    }

    #[test]
    fn secondary_plot_precise_scroll_pans_and_wheel_scroll_zooms_time_only() {
        let (mut price, mut price_state, mut horizontal) = setup_with_secondary_plot();
        let before_price = price.scale().unwrap().range();
        let before_time = horizontal.viewport().unwrap();

        assert!(price.scroll(
            ChartScrollInput::new(300.0, 400.0, 18.0, 24.0, true),
            &mut horizontal,
            &mut price_state
        ));
        let after_pan = horizontal.viewport().unwrap();
        assert_ne!(
            after_pan.visible_range().unwrap(),
            before_time.visible_range().unwrap()
        );
        assert_eq!(after_pan.bar_spacing(), before_time.bar_spacing());
        assert_eq!(price.scale().unwrap().range(), before_price);

        assert!(price.scroll(
            ChartScrollInput::new(300.0, 400.0, 0.0, -80.0, false),
            &mut horizontal,
            &mut price_state
        ));
        assert_ne!(
            horizontal.viewport().unwrap().bar_spacing(),
            after_pan.bar_spacing()
        );
        assert_eq!(price.scale().unwrap().range(), before_price);
        assert!(!price.router.has_pointer_capture());
    }

    #[test]
    fn secondary_geometry_change_cancels_an_active_horizontal_gesture() {
        let (mut price, mut price_state, mut horizontal) = setup_with_secondary_plot();
        assert!(price.begin_drag(300.0, 400.0, &mut price_state));
        assert!(price.drag_to(330.0, 420.0, &mut horizontal, &mut price_state));

        let next_bounds = Some(PlotBounds {
            x: 100.0,
            y: 370.0,
            width: 600.0,
            height: 80.0,
        });
        assert!(price.secondary_geometry_changed(next_bounds));
        if price.secondary_geometry_changed(next_bounds) {
            price.cancel_drag(&mut horizontal, &mut price_state);
        }
        assert!(price.update_secondary_geometry(next_bounds));

        assert!(!horizontal.drag_to(350.0));
        assert!(!price.drag_to(350.0, 440.0, &mut horizontal, &mut price_state));
        assert!(!price_state.is_interacting());
        assert!(!price.router.has_pointer_capture());
    }
}
