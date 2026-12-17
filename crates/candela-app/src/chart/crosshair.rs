//! GPUI-independent adapter between pointer coordinates and chart crosshair contracts.

use candela_chart::{
    data::SharedTimeDomain,
    interaction::{CrosshairLocation, CrosshairPosition, CrosshairState},
    layout::PaneLayout,
    render::{Color, CrosshairSceneBuilder, CrosshairSceneStyle, RenderScene, Stroke},
    scale::{
        HorizontalViewport, LogicalCoordinate, PriceCoordinate, PriceScale, PriceTransform,
        ScreenCoordinate, TimeScale,
    },
    values::FiniteValue,
};

use super::viewport::PlotBounds;

const CROSSHAIR_LAYER: i32 = 100;
const CROSSHAIR_COLOR: Color = Color::rgba(148, 163, 184, 180);
const CROSSHAIR_WIDTH: f64 = 1.0;

/// Owns app-side geometry needed to resolve pointer input into the shared
/// renderer-independent crosshair state.
#[derive(Debug, Default)]
pub(crate) struct ChartCrosshairState {
    state: CrosshairState,
    plot_bounds: Option<PlotBounds>,
    secondary_plot_bounds: Option<PlotBounds>,
    domain: Option<SharedTimeDomain>,
    price_visible: bool,
}

impl ChartCrosshairState {
    /// Refreshes the hit region and shared time-domain snapshot after layout.
    pub(crate) fn update_geometry(&mut self, plot_bounds: PlotBounds, domain: &SharedTimeDomain) {
        self.plot_bounds = Some(plot_bounds);
        self.domain = Some(domain.clone());
    }

    /// Adds another pane to the shared horizontal crosshair hit region.
    pub(crate) fn update_secondary_geometry(&mut self, plot_bounds: PlotBounds) {
        self.secondary_plot_bounds = Some(plot_bounds);
    }

    /// Returns the raw price only while the pointer is inside the price pane.
    pub(crate) fn price_location(&self) -> Option<FiniteValue> {
        self.price_visible
            .then(|| self.state.location())
            .flatten()
            .map(|location| location.price())
    }
    /// Resolves shared time in every pane and a raw price only in the main pane.
    ///
    /// The method does not mutate the viewport, scale, or domain. Invalid or
    /// out-of-plot positions clear the active location.
    pub(crate) fn update_pointer(
        &mut self,
        x: f64,
        y: f64,
        viewport: &HorizontalViewport,
        price_scale: &PriceScale,
    ) -> bool {
        let Some(price_bounds) = self.plot_bounds else {
            self.price_visible = false;
            return self.state.clear();
        };
        let on_price_pane = price_bounds.contains(x, y);
        let bounds = if on_price_pane {
            price_bounds
        } else if let Some(secondary) = self
            .secondary_plot_bounds
            .filter(|bounds| bounds.contains(x, y))
        {
            secondary
        } else {
            self.price_visible = false;
            return self.state.clear();
        };
        let Some(domain) = self.domain.as_ref() else {
            self.price_visible = false;
            return self.state.clear();
        };

        let Ok(horizontal_coordinate) = ScreenCoordinate::new(x - bounds.x) else {
            self.price_visible = false;
            return self.state.clear();
        };
        let Ok(time_scale) = TimeScale::new(domain, viewport) else {
            self.price_visible = false;
            return self.state.clear();
        };
        let Ok(Some(logical_index)) = time_scale.coordinate_to_logical(horizontal_coordinate)
        else {
            self.price_visible = false;
            return self.state.clear();
        };
        let Some(horizontal) = CrosshairPosition::at(logical_index, domain) else {
            self.price_visible = false;
            return self.state.clear();
        };

        let price = if on_price_pane {
            let Ok(vertical_coordinate) = PriceCoordinate::new(y - bounds.y) else {
                self.price_visible = false;
                return self.state.clear();
            };
            let Ok(price) =
                price_scale.coordinate_to_price(vertical_coordinate, &PriceTransform::normal())
            else {
                self.price_visible = false;
                return self.state.clear();
            };
            let Ok(price) = FiniteValue::new(price) else {
                self.price_visible = false;
                return self.state.clear();
            };
            self.price_visible = true;
            price
        } else {
            self.price_visible = false;
            match self.state.location() {
                Some(location) => location.price(),
                None => {
                    let Ok(price) = FiniteValue::new(0.0) else {
                        return self.state.clear();
                    };
                    price
                }
            }
        };

        self.state.update(CrosshairLocation::new(horizontal, price))
    }

    /// Returns the active resolved location for app-owned axis annotations.
    pub(crate) fn location(&self) -> Option<CrosshairLocation> {
        self.state.location()
    }

    /// Clears the active crosshair without changing its mode.
    pub(crate) fn clear(&mut self) -> bool {
        self.price_visible = false;
        self.state.clear()
    }

    /// Appends the current crosshair lines to the chart scene.
    pub(crate) fn append_scene(
        &self,
        scene: &mut RenderScene,
        pane: &PaneLayout,
        viewport: &HorizontalViewport,
        price_scale: &PriceScale,
    ) {
        let Some(location) = self.state.location() else {
            return;
        };
        let Ok(logical) = LogicalCoordinate::from_index(location.horizontal().logical_index())
        else {
            return;
        };
        let Ok(x) = viewport.transform().logical_to_screen(logical) else {
            return;
        };
        let Ok(y) =
            price_scale.price_to_coordinate(location.price().get(), &PriceTransform::normal())
        else {
            return;
        };
        let Ok(vertical) = Stroke::new(CROSSHAIR_COLOR, CROSSHAIR_WIDTH) else {
            return;
        };
        let Ok(horizontal) = Stroke::new(CROSSHAIR_COLOR, CROSSHAIR_WIDTH) else {
            return;
        };
        let horizontal = self.price_visible.then_some(horizontal);
        let Ok(style) = CrosshairSceneStyle::new(Some(vertical), horizontal) else {
            return;
        };
        let _ = CrosshairSceneBuilder::append(scene, pane, x, y, style, CROSSHAIR_LAYER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candela_chart::{
        data::{LogicalIndex, SharedTimeDomain},
        layout::{ChartLayout, LayoutOptions, PaneId, PaneSpec},
        scale::{PriceScaleMode, PriceScaleOptions, PriceScaleRange},
        time::{CalendarDate, TimePoint},
    };

    fn setup() -> (
        ChartCrosshairState,
        SharedTimeDomain,
        HorizontalViewport,
        PriceScale,
        PaneLayout,
        PlotBounds,
    ) {
        let times =
            (1..=8).map(|day| TimePoint::CalendarDate(CalendarDate::new(2026, 12, day).unwrap()));
        let domain = SharedTimeDomain::from_time_points(times).unwrap();
        let viewport = HorizontalViewport::new(600.0, 8.0, 0.0, LogicalIndex::new(7)).unwrap();
        let price_scale = PriceScale::new(
            300.0,
            PriceScaleRange::new(35.0, 75.0).unwrap(),
            PriceScaleOptions::new(PriceScaleMode::Normal),
        )
        .unwrap();
        let layout = ChartLayout::compute(
            648.0,
            324.0,
            &[PaneSpec::new(PaneId::new(1), 1.0, 0.0).unwrap()],
            LayoutOptions::new(48.0, 24.0, 0.0).unwrap(),
        )
        .unwrap();
        let pane = layout.panes()[0];
        let plot = pane.plot();
        let bounds = PlotBounds {
            x: 100.0 + plot.x(),
            y: 50.0 + plot.y(),
            width: plot.width(),
            height: plot.height(),
        };
        let mut state = ChartCrosshairState::default();
        state.update_geometry(bounds, &domain);
        (state, domain, viewport, price_scale, pane, bounds)
    }

    #[test]
    fn pointer_maps_to_an_exact_shared_time_point_and_raw_price() {
        let (mut state, domain, viewport, price_scale, _, bounds) = setup();
        let x = bounds.x
            + viewport
                .transform()
                .logical_to_screen(LogicalCoordinate::from_index(LogicalIndex::new(4)).unwrap())
                .unwrap()
                .get();
        let y = bounds.y
            + price_scale
                .price_to_coordinate(55.0, &PriceTransform::normal())
                .unwrap()
                .get();

        assert!(state.update_pointer(x, y, &viewport, &price_scale));
        let location = state.location().unwrap();
        assert_eq!(location.horizontal().logical_index(), LogicalIndex::new(4));
        assert_eq!(
            location.horizontal().time(),
            domain.time_at(LogicalIndex::new(4)).unwrap()
        );
        assert!((location.price().get() - 55.0).abs() < 1e-10);
    }

    #[test]
    fn pointer_outside_plot_clears_the_active_location() {
        let (mut state, _, viewport, price_scale, _, bounds) = setup();
        let x = viewport
            .transform()
            .logical_to_screen(LogicalCoordinate::from_index(LogicalIndex::new(4)).unwrap())
            .unwrap()
            .get();
        let y = price_scale
            .price_to_coordinate(55.0, &PriceTransform::normal())
            .unwrap()
            .get();
        assert!(state.update_pointer(bounds.x + x, bounds.y + y, &viewport, &price_scale));
        assert!(state.update_pointer(bounds.x - 1.0, bounds.y + y, &viewport, &price_scale));
        assert_eq!(state.location(), None);
    }

    #[test]
    fn scene_uses_the_resolved_coordinates_and_crosshair_layer() {
        let (mut state, _, viewport, price_scale, pane, bounds) = setup();
        let logical = LogicalIndex::new(4);
        let x = viewport
            .transform()
            .logical_to_screen(LogicalCoordinate::from_index(logical).unwrap())
            .unwrap();
        let y = price_scale
            .price_to_coordinate(55.0, &PriceTransform::normal())
            .unwrap();
        assert!(state.update_pointer(
            bounds.x + x.get(),
            bounds.y + y.get(),
            &viewport,
            &price_scale
        ));

        let mut scene = RenderScene::new();
        state.append_scene(&mut scene, &pane, &viewport, &price_scale);
        assert_eq!(scene.len(), 2);
        assert!(
            scene
                .commands()
                .iter()
                .all(|command| command.layer() == CROSSHAIR_LAYER)
        );
    }

    #[test]
    fn invalid_pointer_does_not_mutate_viewport_or_scale() {
        let (mut state, _, viewport, price_scale, _, bounds) = setup();
        let original_viewport = viewport;
        let original_scale = price_scale;

        assert!(!state.update_pointer(f64::NAN, bounds.y + 20.0, &viewport, &price_scale,));
        assert_eq!(viewport, original_viewport);
        assert_eq!(price_scale, original_scale);
        assert_eq!(state.location(), None);
    }

    #[test]
    fn pointer_over_secondary_pane_updates_shared_time_without_price_coordinate() {
        let (mut state, _, viewport, price_scale, pane, bounds) = setup();
        let secondary = PlotBounds {
            x: bounds.x,
            y: bounds.y + bounds.height + 12.0,
            width: bounds.width,
            height: 90.0,
        };
        state.update_secondary_geometry(secondary);
        let x = bounds.x
            + viewport
                .transform()
                .logical_to_screen(LogicalCoordinate::from_index(LogicalIndex::new(4)).unwrap())
                .unwrap()
                .get();

        assert!(state.update_pointer(x, secondary.y + 40.0, &viewport, &price_scale));
        assert_eq!(
            state.location().unwrap().horizontal().logical_index(),
            LogicalIndex::new(4)
        );
        assert_eq!(state.price_location(), None);

        let mut scene = RenderScene::new();
        state.append_scene(&mut scene, &pane, &viewport, &price_scale);
        assert_eq!(scene.commands().len(), 1);
        assert!(matches!(
            scene.commands()[0].primitive(),
            candela_chart::render::Primitive::Line { .. }
        ));
    }
}
