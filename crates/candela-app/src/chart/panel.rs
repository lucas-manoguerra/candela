//! First app-owned chart workspace panel.

use candela_chart::{
    layout::{ChartLayout, LayoutOptions, PaneId, PaneSpec},
    render::{BaselineSceneBuilder, BaselineStyle, Color, RenderScene, Stroke},
    scale::{
        HorizontalScaleTransform, PriceScale, PriceScaleMode, PriceScaleOptions, PriceScaleRange,
        PriceTransform,
    },
};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Window,
    component::dock::{BasePanel, Panel, PanelEvent},
    div,
    prelude::*,
};

use super::{demo_market_series, gpui_renderer, market_series::project_market_bar_series};

pub(crate) const CHART_PANEL: &str = "CandelaChartWorkspace";

pub(crate) struct ChartWorkspacePanel {
    focus_handle: FocusHandle,
}

impl ChartWorkspacePanel {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl BasePanel for ChartWorkspacePanel {
    fn panel_name(&self) -> &'static str {
        CHART_PANEL
    }
}

impl Panel for ChartWorkspacePanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Espacio de gráficos"
    }
}

impl EventEmitter<PanelEvent> for ChartWorkspacePanel {}

impl Focusable for ChartWorkspacePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ChartWorkspacePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let series_label = demo_series_label();
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(div().text_sm().child(series_label))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(gpui_renderer::render_scene(|bounds| {
                        build_demo_scene(
                            f64::from(bounds.size.width),
                            f64::from(bounds.size.height),
                        )
                    })),
            )
    }
}

fn demo_series_label() -> String {
    let fallback = "Datos de demostración · serie sintética, no representa precios en vivo";
    let Ok(source) = demo_market_series::build_demo_market_series() else {
        return fallback.to_owned();
    };
    let Ok(projected) = project_market_bar_series(&source) else {
        return fallback.to_owned();
    };
    let instrument = projected
        .instrument_id()
        .as_str()
        .strip_prefix("instrument:")
        .unwrap_or_else(|| projected.instrument_id().as_str());
    let timeframe = projected
        .timeframe()
        .as_calendar()
        .map(|interval| {
            let unit = if interval.count() == 1 {
                "día"
            } else {
                "días"
            };
            format!("{} {unit}", interval.count())
        })
        .unwrap_or_else(|| "timeframe desconocido".to_owned());

    format!("{fallback} · {instrument} · {timeframe}")
}

/// Build a responsive baseline scene from the domain-backed demonstration series.
/// Invalid data or too-small bounds produce an empty scene rather than invalid geometry.
fn build_demo_scene(width: f64, height: f64) -> RenderScene {
    let mut scene = RenderScene::new();
    if !width.is_finite() || !height.is_finite() || width < 180.0 || height < 120.0 {
        return scene;
    }

    let Ok(source) = demo_market_series::build_demo_market_series() else {
        return scene;
    };
    let Ok(projected) = project_market_bar_series(&source) else {
        return scene;
    };

    let series = projected.observations();
    let domain = projected.shared_time_domain();
    let index_map = projected.index_map();

    let Ok(pane_spec) = PaneSpec::new(PaneId::new(1), 1.0, 0.0) else {
        return scene;
    };
    let Ok(layout_options) = LayoutOptions::new(48.0, 24.0, 0.0) else {
        return scene;
    };
    let Ok(layout) = ChartLayout::compute(width, height, &[pane_spec], layout_options) else {
        return scene;
    };
    let Some(pane) = layout.panes().first() else {
        return scene;
    };
    let Some(last_index) = domain.last_index() else {
        return scene;
    };
    let Ok(horizontal) = HorizontalScaleTransform::new(pane.plot().width(), 20.0, 0.0, last_index)
    else {
        return scene;
    };
    let Ok(range) = PriceScaleRange::new(35.0, 75.0) else {
        return scene;
    };
    let Ok(value_scale) = PriceScale::new(
        pane.plot().height(),
        range,
        PriceScaleOptions::new(PriceScaleMode::Normal),
    ) else {
        return scene;
    };

    let Ok(line) = Stroke::new(Color::rgba(59, 130, 246, 255), 2.0) else {
        return scene;
    };
    let style = BaselineStyle::new(
        Color::rgba(34, 197, 94, 105),
        Color::rgba(239, 68, 68, 105),
        line,
    );
    if BaselineSceneBuilder::append(
        &mut scene,
        pane,
        series,
        index_map,
        horizontal,
        &value_scale,
        &PriceTransform::normal(),
        50.0,
        style,
        1,
    )
    .is_err()
    {
        return RenderScene::new();
    }

    scene
}

#[cfg(test)]
mod demo_scene_tests {
    use super::*;

    fn signature(scene: &RenderScene) -> Vec<String> {
        scene
            .commands()
            .iter()
            .map(|command| format!("{:?}", command.primitive()))
            .collect()
    }

    fn max_x(scene: &RenderScene) -> f64 {
        scene
            .commands()
            .iter()
            .flat_map(|command| match command.primitive() {
                candela_chart::render::Primitive::Polygon { points, .. } => {
                    points.iter().map(|point| point.x()).collect::<Vec<_>>()
                }
                candela_chart::render::Primitive::Line { from, to, .. } => {
                    vec![from.x(), to.x()]
                }
                _ => Vec::new(),
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }

    fn max_y(scene: &RenderScene) -> f64 {
        scene
            .commands()
            .iter()
            .flat_map(|command| match command.primitive() {
                candela_chart::render::Primitive::Polygon { points, .. } => {
                    points.iter().map(|point| point.y()).collect::<Vec<_>>()
                }
                candela_chart::render::Primitive::Line { from, to, .. } => {
                    vec![from.y(), to.y()]
                }
                _ => Vec::new(),
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }

    #[test]
    fn demo_series_label_identifies_the_domain_fixture_as_non_live() {
        let label = demo_series_label();

        assert!(label.contains("Datos de demostración"));
        assert!(label.contains("no representa precios en vivo"));
        assert!(label.contains("DEMO-USD"));
        assert!(label.contains("1 día"));
    }

    #[test]
    fn demo_scene_is_deterministic() {
        let first = build_demo_scene(640.0, 360.0);
        let second = build_demo_scene(640.0, 360.0);

        assert!(!first.commands().is_empty());
        assert_eq!(signature(&first), signature(&second));
    }

    #[test]
    fn demo_scene_geometry_tracks_available_dimensions() {
        let compact = build_demo_scene(640.0, 360.0);
        let expanded = build_demo_scene(900.0, 500.0);

        assert!(!compact.commands().is_empty());
        assert!(!expanded.commands().is_empty());
        assert!(max_x(&expanded) > max_x(&compact));
        assert!(max_y(&expanded) > max_y(&compact));
    }

    #[test]
    fn invalid_and_too_small_bounds_produce_empty_scenes() {
        assert!(build_demo_scene(0.0, 0.0).commands().is_empty());
        assert!(build_demo_scene(160.0, 400.0).commands().is_empty());
        assert!(build_demo_scene(f64::NAN, 400.0).commands().is_empty());
        assert!(build_demo_scene(400.0, f64::INFINITY).commands().is_empty());
    }
}
