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
    selected: Option<usize>,
    undo: Vec<Vec<HorizontalPriceLevel>>,
    redo: Vec<Vec<HorizontalPriceLevel>>,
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

    fn checkpoint(&mut self) {
        self.undo.push(self.levels.clone());
        self.redo.clear();
    }

    pub(crate) fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.levels.clone());
        self.levels = previous;
        self.selected = self.selected.filter(|index| *index < self.levels.len());
        true
    }

    pub(crate) fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.levels.clone());
        self.levels = next;
        self.selected = self.selected.filter(|index| *index < self.levels.len());
        true
    }

    pub(crate) fn begin_edit(&mut self) {
        self.checkpoint();
    }
    pub(crate) fn add_horizontal_line(&mut self, price: f64) -> bool {
        if !price.is_finite() {
            return false;
        }
        self.checkpoint();
        self.levels.push(HorizontalPriceLevel { price });
        self.selected = Some(self.levels.len() - 1);
        self.tool = DrawingTool::Cursor;
        true
    }

    #[cfg(test)]
    pub(crate) fn remove_last(&mut self) -> bool {
        if self.levels.is_empty() {
            return false;
        }
        self.checkpoint();
        let removed = self.levels.pop().is_some();
        if removed {
            self.selected = self.levels.len().checked_sub(1);
        }
        removed
    }

    pub(crate) fn select_nearest(&mut self, y: f64, plot_y: f64, scale: &PriceScale) -> bool {
        let previous = self.selected;
        self.selected = self
            .levels
            .iter()
            .enumerate()
            .filter_map(|(index, level)| {
                let coordinate = scale
                    .price_to_coordinate(level.price, &PriceTransform::normal())
                    .ok()?;
                let distance = (plot_y + coordinate.get() - y).abs();
                (distance <= 7.0).then_some((index, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index);
        previous != self.selected
    }

    pub(crate) fn has_selection(&self) -> bool {
        self.selected.is_some_and(|index| index < self.levels.len())
    }

    pub(crate) fn update_selected_price(&mut self, price: f64) -> bool {
        if !price.is_finite() {
            return false;
        }
        let Some(level) = self.selected.and_then(|index| self.levels.get_mut(index)) else {
            return false;
        };
        if (level.price - price).abs() <= f64::EPSILON {
            return false;
        }
        level.price = price;
        true
    }

    pub(crate) fn remove_selected(&mut self) -> bool {
        let Some(index) = self.selected.filter(|index| *index < self.levels.len()) else {
            return false;
        };
        self.checkpoint();
        self.levels.remove(index);
        self.selected = if self.levels.is_empty() {
            None
        } else {
            Some(index.min(self.levels.len() - 1))
        };
        true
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
        for (index, level) in self.levels.iter().enumerate() {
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
            let selected_stroke = if self.selected == Some(index) {
                Stroke::new(Color::rgba(245, 158, 11, 255), 2.0).unwrap_or(stroke)
            } else {
                stroke
            };
            let _ = scene.push(
                DRAWING_LAYER,
                Primitive::Line {
                    from,
                    to,
                    stroke: selected_stroke,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_restore_add_move_and_delete_operations() {
        let mut state = ChartDrawingState::default();
        assert!(state.add_horizontal_line(100.0));
        assert!(state.add_horizontal_line(110.0));
        assert!(state.undo());
        assert_eq!(state.levels().len(), 1);
        assert!(state.redo());
        assert_eq!(state.levels().len(), 2);
        state.selected = Some(1);
        state.begin_edit();
        assert!(state.update_selected_price(125.0));
        assert!(state.undo());
        assert_eq!(state.levels()[1].price(), 110.0);
        assert!(state.redo());
        assert_eq!(state.levels()[1].price(), 125.0);
        assert!(state.remove_selected());
        assert!(state.undo());
        assert_eq!(state.levels().len(), 2);
        assert_eq!(state.levels()[1].price(), 125.0);
    }

    #[test]
    fn a_new_edit_discards_the_redo_branch() {
        let mut state = ChartDrawingState::default();
        assert!(state.add_horizontal_line(100.0));
        assert!(state.undo());
        assert!(state.add_horizontal_line(200.0));
        assert!(!state.redo());
        assert_eq!(state.levels()[0].price(), 200.0);
    }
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
    fn selected_level_can_be_removed_without_removing_other_drawings() {
        let mut state = ChartDrawingState::default();
        assert!(state.add_horizontal_line(100.0));
        assert!(state.add_horizontal_line(101.0));
        assert!(state.remove_selected());
        assert_eq!(state.levels().len(), 1);
        assert_eq!(state.levels()[0].price(), 100.0);
        assert!(state.remove_selected());
        assert!(!state.remove_selected());
    }

    #[test]
    fn selected_level_can_be_moved_and_rejects_non_finite_prices() {
        let mut state = ChartDrawingState::default();
        assert!(state.add_horizontal_line(100.0));
        assert!(state.update_selected_price(125.5));
        assert_eq!(state.levels()[0].price(), 125.5);
        assert!(!state.update_selected_price(f64::NAN));
        assert_eq!(state.levels()[0].price(), 125.5);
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
