//! Persistent-in-session chart drawing primitives and their interaction mode.

use candela_chart::{
    layout::PaneLayout,
    render::{Color, Point, Primitive, RenderScene, Stroke},
    scale::{PriceScale, PriceTransform},
};

const DRAWING_LAYER: i32 = 40;
const LEVEL_COLOR: Color = Color::rgba(59, 130, 246, 230);
const LEVEL_WIDTH: f64 = 1.25;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum DrawingTool {
    #[default]
    Cursor,
    HorizontalLine,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HorizontalPriceLevel {
    price: f64,
}

impl HorizontalPriceLevel {
    #[cfg(test)]
    pub(crate) fn price(self) -> f64 {
        self.price
    }
}

#[derive(Debug, Default)]
pub(crate) struct ChartDrawingState {
    tool: DrawingTool,
    levels: Vec<HorizontalPriceLevel>,
}

impl ChartDrawingState {
    pub(crate) fn tool(&self) -> DrawingTool {
        self.tool
    }

    pub(crate) fn toggle_horizontal_line(&mut self) -> DrawingTool {
        self.tool = if self.tool == DrawingTool::HorizontalLine {
            DrawingTool::Cursor
        } else {
            DrawingTool::HorizontalLine
        };
        self.tool
    }

    pub(crate) fn add_horizontal_line(&mut self, price: f64) -> bool {
        if !price.is_finite() {
            return false;
        }
        self.levels.push(HorizontalPriceLevel { price });
        self.tool = DrawingTool::Cursor;
        true
    }

    pub(crate) fn remove_last(&mut self) -> bool {
        self.levels.pop().is_some()
    }

    #[cfg(test)]
    pub(crate) fn levels(&self) -> &[HorizontalPriceLevel] {
        &self.levels
    }

    pub(crate) fn append_scene(
        &self,
        scene: &mut RenderScene,
        pane: &PaneLayout,
        scale: &PriceScale,
    ) {
        let plot = pane.plot();
        let Ok(stroke) = Stroke::new(LEVEL_COLOR, LEVEL_WIDTH) else {
            return;
        };
        for level in &self.levels {
            let Ok(coordinate) = scale.price_to_coordinate(level.price, &PriceTransform::normal())
            else {
                continue;
            };
            let y = plot.y() + coordinate.get();
            let (Ok(from), Ok(to)) = (
                Point::new(plot.x(), y),
                Point::new(plot.x() + plot.width(), y),
            ) else {
                continue;
            };
            let _ = scene.push(DRAWING_LAYER, Primitive::Line { from, to, stroke });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_line_tool_is_one_shot_and_restores_cursor_mode() {
        let mut state = ChartDrawingState::default();
        assert_eq!(state.toggle_horizontal_line(), DrawingTool::HorizontalLine);
        assert!(state.add_horizontal_line(123.45));
        assert_eq!(state.tool(), DrawingTool::Cursor);
        assert_eq!(state.levels().len(), 1);
        assert_eq!(state.levels()[0].price(), 123.45);
    }

    #[test]
    fn invalid_prices_are_rejected_without_mutating_state() {
        let mut state = ChartDrawingState::default();
        assert!(!state.add_horizontal_line(f64::NAN));
        assert!(!state.add_horizontal_line(f64::INFINITY));
        assert!(state.levels().is_empty());
    }

    #[test]
    fn appends_each_price_level_as_a_chart_line_primitive() {
        use candela_chart::{
            layout::{ChartLayout, LayoutOptions, PaneId, PaneSpec},
            render::Primitive,
            scale::{PriceScaleMode, PriceScaleOptions, PriceScaleRange},
        };

        let layout = ChartLayout::compute(
            640.0,
            360.0,
            &[PaneSpec::new(PaneId::new(1), 1.0, 0.0).unwrap()],
            LayoutOptions::new(48.0, 24.0, 0.0).unwrap(),
        )
        .unwrap();
        let pane = layout.panes()[0];
        let scale = PriceScale::new(
            pane.plot().height(),
            PriceScaleRange::new(0.0, 100.0).unwrap(),
            PriceScaleOptions::new(PriceScaleMode::Normal),
        )
        .unwrap();
        let mut state = ChartDrawingState::default();
        assert!(state.add_horizontal_line(50.0));
        assert!(state.add_horizontal_line(75.0));
        let mut scene = RenderScene::new();

        state.append_scene(&mut scene, &pane, &scale);

        assert_eq!(scene.commands().len(), 2);
        assert!(
            scene
                .commands()
                .iter()
                .all(|command| { matches!(command.primitive(), Primitive::Line { .. }) })
        );
    }

    #[test]
    fn removing_last_level_is_safe_for_empty_and_populated_state() {
        let mut state = ChartDrawingState::default();
        assert!(!state.remove_last());
        assert!(state.add_horizontal_line(100.0));
        assert!(state.add_horizontal_line(101.0));
        assert!(state.remove_last());
        assert_eq!(state.levels()[0].price(), 100.0);
        assert!(state.remove_last());
        assert!(!state.remove_last());
    }
}
