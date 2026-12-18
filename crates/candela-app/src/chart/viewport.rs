//! App-owned horizontal chart viewport and pointer gesture state.

use candela_chart::{
    chart::DataChangeBatch,
    data::LogicalIndex,
    scale::{HorizontalDataDomainChange, HorizontalViewport, ScreenCoordinate},
};

const INITIAL_BAR_SPACING: f64 = 8.0;
const INITIAL_RIGHT_MARGIN_BARS: f64 = 2.0;
const WHEEL_ZOOM_SENSITIVITY: f64 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlotBounds {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

impl PlotBounds {
    pub(crate) fn contains(self, x: f64, y: f64) -> bool {
        x.is_finite()
            && y.is_finite()
            && x >= self.x
            && x <= self.x + self.width
            && y >= self.y
            && y <= self.y + self.height
    }
}

/// Owns derived chart navigation state; it never mutates domain observations.
#[derive(Debug, Default)]
pub(crate) struct ChartViewportState {
    viewport: Option<HorizontalViewport>,
    plot_bounds: Option<PlotBounds>,
    drag_last_x: Option<f64>,
}

impl ChartViewportState {
    pub(crate) fn update_plot(&mut self, bounds: PlotBounds, last_index: LogicalIndex) -> bool {
        if !bounds.x.is_finite()
            || !bounds.y.is_finite()
            || !bounds.width.is_finite()
            || !bounds.height.is_finite()
            || bounds.width <= 0.0
            || bounds.height <= 0.0
        {
            return false;
        }

        let viewport = match self.viewport {
            Some(mut viewport) if viewport.base_index() == last_index => {
                if (viewport.plot_width() - bounds.width).abs() > f64::EPSILON
                    && viewport.resize(bounds.width, true).is_err()
                {
                    return false;
                }
                viewport
            }
            _ => {
                let Ok(mut viewport) =
                    HorizontalViewport::new(bounds.width, INITIAL_BAR_SPACING, 0.0, last_index)
                else {
                    return false;
                };
                if viewport
                    .fit_content(last_index, INITIAL_RIGHT_MARGIN_BARS)
                    .is_err()
                {
                    return false;
                }
                viewport
            }
        };

        self.viewport = Some(viewport);
        self.plot_bounds = Some(bounds);
        true
    }

    /// Applies committed chart-domain changes without recreating the viewport.
    /// If journal history was truncated or a transition is stale, it safely resets
    /// the base to the current domain instead of replaying an incomplete history.
    pub(crate) fn apply_data_changes(
        &mut self,
        batch: &DataChangeBatch,
        current_last_index: Option<LogicalIndex>,
    ) -> bool {
        let Some(mut candidate) = self.viewport else {
            return true;
        };
        if batch.history_truncated() {
            return self.reset_to_current_domain(candidate, current_last_index);
        }
        for change in batch.changes() {
            if let Some(transition) = HorizontalDataDomainChange::from_chart_data_change(change)
                && candidate.update_data_domain(transition).is_err()
            {
                return self.reset_to_current_domain(candidate, current_last_index);
            }
        }
        self.viewport = Some(candidate);
        true
    }

    fn reset_to_current_domain(
        &mut self,
        mut candidate: HorizontalViewport,
        current_last_index: Option<LogicalIndex>,
    ) -> bool {
        let Some(new_base_index) = current_last_index else {
            self.viewport = None;
            self.plot_bounds = None;
            self.drag_last_x = None;
            return true;
        };
        if candidate
            .update_data_domain(HorizontalDataDomainChange::Reset { new_base_index })
            .is_err()
        {
            return false;
        }
        self.viewport = Some(candidate);
        true
    }

    /// Zooms around the horizontal center of the current plot.
    pub(crate) fn zoom_center(&mut self, factor: f64) -> bool {
        let Some(bounds) = self.plot_bounds else {
            return false;
        };
        let Some(viewport) = self.viewport.as_mut() else {
            return false;
        };
        let Ok(anchor) = ScreenCoordinate::new(bounds.width / 2.0) else {
            return false;
        };
        viewport.zoom_about(anchor, factor).is_ok()
    }

    /// Restores the complete available time domain with the standard right margin.
    pub(crate) fn fit_content(&mut self) -> bool {
        let Some(viewport) = self.viewport.as_mut() else {
            return false;
        };
        let last_index = viewport.base_index();
        viewport
            .fit_content(last_index, INITIAL_RIGHT_MARGIN_BARS)
            .is_ok()
    }

    pub(crate) fn plot_bounds(&self) -> Option<PlotBounds> {
        self.plot_bounds
    }

    pub(crate) fn viewport(&self) -> Option<HorizontalViewport> {
        self.viewport
    }

    /// Publishes a horizontal viewport snapshot produced by the shared chart-pan router.
    pub(crate) fn apply_pan_snapshot(&mut self, next: HorizontalViewport) -> bool {
        let Some(current) = self.viewport else {
            return false;
        };
        if current.plot_width() != next.plot_width()
            || current.bar_spacing() != next.bar_spacing()
            || current.base_index() != next.base_index()
        {
            return false;
        }
        self.viewport = Some(next);
        true
    }

    /// Starts horizontal navigation after an owning pane has validated the hit target.
    #[cfg(test)]
    pub(crate) fn begin_drag(&mut self, x: f64, y: f64) -> bool {
        if !self.plot_contains(x, y) {
            return false;
        }
        self.begin_drag_from_plot(x)
    }

    pub(crate) fn begin_drag_from_plot(&mut self, x: f64) -> bool {
        if !x.is_finite() || self.viewport.is_none() {
            return false;
        }
        self.drag_last_x = Some(x);
        true
    }

    pub(crate) fn drag_to(&mut self, x: f64) -> bool {
        let Some(previous_x) = self.drag_last_x else {
            return false;
        };
        if !x.is_finite() {
            return false;
        }
        let delta = x - previous_x;
        self.drag_last_x = Some(x);
        self.pan_by_pixels(delta)
    }

    pub(crate) fn end_drag(&mut self) {
        self.drag_last_x = None;
    }

    pub(crate) fn scroll(
        &mut self,
        x: f64,
        y: f64,
        delta_x: f64,
        delta_y: f64,
        precise: bool,
    ) -> bool {
        if !self.plot_contains(x, y) {
            return false;
        }
        self.scroll_from_plot(x, delta_x, delta_y, precise)
    }

    /// Applies horizontal navigation after an owning pane has validated the hit target.
    pub(crate) fn scroll_from_plot(
        &mut self,
        x: f64,
        delta_x: f64,
        delta_y: f64,
        precise: bool,
    ) -> bool {
        if !x.is_finite() || !delta_x.is_finite() || !delta_y.is_finite() {
            return false;
        }

        if precise {
            let delta = if delta_x.abs() > f64::EPSILON {
                delta_x
            } else {
                delta_y
            };
            self.pan_by_pixels(-delta)
        } else {
            let factor = wheel_zoom_factor(delta_y);
            self.zoom_at(x, factor)
        }
    }

    pub(crate) fn zoom_at(&mut self, global_x: f64, factor: f64) -> bool {
        let Some(bounds) = self.plot_bounds else {
            return false;
        };
        let Some(viewport) = self.viewport.as_mut() else {
            return false;
        };
        let Ok(anchor) = ScreenCoordinate::new(global_x - bounds.x) else {
            return false;
        };
        viewport.zoom_about(anchor, factor).is_ok()
    }

    pub(crate) fn pan_by_pixels(&mut self, delta_x: f64) -> bool {
        if !delta_x.is_finite() {
            return false;
        }
        let Some(viewport) = self.viewport.as_mut() else {
            return false;
        };
        let logical_delta = -delta_x / viewport.bar_spacing();
        viewport.pan_by(logical_delta).is_ok()
    }

    fn plot_contains(&self, x: f64, y: f64) -> bool {
        self.plot_bounds.is_some_and(|bounds| bounds.contains(x, y))
    }
}

pub(crate) fn wheel_zoom_factor(delta_y: f64) -> f64 {
    (-delta_y * WHEEL_ZOOM_SENSITIVITY).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> ChartViewportState {
        let mut state = ChartViewportState::default();
        assert!(state.update_plot(
            PlotBounds {
                x: 100.0,
                y: 40.0,
                width: 600.0,
                height: 300.0,
            },
            LogicalIndex::new(8),
        ));
        state
    }

    fn close(left: f64, right: f64) {
        assert!((left - right).abs() < 1e-8, "{left} != {right}");
    }

    #[test]
    fn initial_view_fits_the_domain_and_keeps_a_right_margin() {
        let state = state();
        let viewport = state.viewport().unwrap();
        let range = viewport.visible_range().unwrap();

        assert!(range.from().get() <= 0.0);
        assert!(range.to().get() >= 8.0);
        assert!(viewport.right_offset() >= 0.0);
    }

    #[test]
    fn applies_core_pan_snapshots_only_when_viewport_geometry_matches() {
        let mut state = state();
        let mut moved = state.viewport().unwrap();
        moved.pan_by(2.0).unwrap();

        assert!(state.apply_pan_snapshot(moved));
        assert_eq!(state.viewport(), Some(moved));

        let resized =
            HorizontalViewport::new(500.0, moved.bar_spacing(), 0.0, moved.base_index()).unwrap();
        assert!(!state.apply_pan_snapshot(resized));
        assert_eq!(state.viewport(), Some(moved));
    }

    #[test]
    fn zoom_keeps_the_logical_coordinate_under_the_pointer() {
        let mut state = state();
        let viewport = state.viewport().unwrap();
        let anchor = ScreenCoordinate::new(240.0).unwrap();
        let before = viewport.transform().screen_to_logical(anchor).unwrap();

        assert!(state.zoom_at(340.0, 1.25));
        let after = state
            .viewport()
            .unwrap()
            .transform()
            .screen_to_logical(anchor)
            .unwrap();
        close(before.get(), after.get());
    }

    #[test]
    fn dragging_right_moves_the_visible_range_toward_older_bars() {
        let mut state = state();
        let before = state.viewport().unwrap().visible_range().unwrap();

        assert!(state.begin_drag(300.0, 100.0));
        assert!(state.drag_to(320.0));
        let after = state.viewport().unwrap().visible_range().unwrap();

        assert!(after.from().get() < before.from().get());
        state.end_drag();
        assert!(!state.drag_to(340.0));
    }

    #[test]
    fn precise_scroll_pans_and_wheel_scroll_zooms() {
        let mut state = state();
        let before = state.viewport().unwrap();

        assert!(state.scroll(340.0, 100.0, 0.0, 24.0, true));
        let after_pan = state.viewport().unwrap();
        assert_ne!(
            before.visible_range().unwrap(),
            after_pan.visible_range().unwrap()
        );
        assert_eq!(before.bar_spacing(), after_pan.bar_spacing());

        assert!(state.scroll(340.0, 100.0, 0.0, 1.0, false));
        assert_ne!(
            after_pan.bar_spacing(),
            state.viewport().unwrap().bar_spacing()
        );
    }

    #[test]
    fn center_zoom_changes_spacing_without_losing_the_plot_anchor() {
        let mut state = state();
        let before = state.viewport().unwrap().bar_spacing();
        assert!(state.zoom_center(1.25));
        assert!(state.viewport().unwrap().bar_spacing() > before);
        assert!(state.zoom_center(0.8));
        let after = state.viewport().unwrap().bar_spacing();
        close(before, after);
    }

    #[test]
    fn fit_content_restores_the_full_domain_after_zoom_and_pan() {
        let mut state = state();
        assert!(state.zoom_center(2.0));
        assert!(state.pan_by_pixels(90.0));
        assert!(state.fit_content());
        let viewport = state.viewport().unwrap();
        let range = viewport.visible_range().unwrap();
        assert!(range.from().get() <= 0.0);
        assert!(range.to().get() >= viewport.base_index().get() as f64);
        assert!(viewport.right_offset() >= 0.0);
    }

    #[test]
    fn resize_preserves_the_visible_logical_range() {
        let mut state = state();
        let before = state.viewport().unwrap().visible_range().unwrap();

        assert!(state.update_plot(
            PlotBounds {
                x: 100.0,
                y: 40.0,
                width: 900.0,
                height: 450.0,
            },
            LogicalIndex::new(8),
        ));
        let after = state.viewport().unwrap().visible_range().unwrap();

        close(before.from().get(), after.from().get());
        close(before.to().get(), after.to().get());
    }

    #[test]
    fn invalid_inputs_and_outside_gestures_do_not_corrupt_state() {
        let mut state = state();
        let before = state.viewport().unwrap();

        assert!(!state.begin_drag(10.0, 10.0));
        assert!(!state.scroll(10.0, 10.0, 0.0, 12.0, false));
        assert!(!state.scroll(340.0, 100.0, f64::NAN, 1.0, false));
        assert!(!state.zoom_at(f64::NAN, 1.2));
        assert_eq!(before, state.viewport().unwrap());
        assert!(!state.update_plot(
            PlotBounds {
                x: 0.0,
                y: 0.0,
                width: f64::NAN,
                height: 10.0,
            },
            LogicalIndex::new(8),
        ));
        assert_eq!(before, state.viewport().unwrap());
    }

    #[test]
    fn wheel_zoom_factor_is_finite_and_directional() {
        assert!(wheel_zoom_factor(10.0) < 1.0);
        assert!(wheel_zoom_factor(-10.0) > 1.0);
        assert_eq!(wheel_zoom_factor(0.0), 1.0);
        assert!(wheel_zoom_factor(f64::NAN).is_nan());
    }
}
