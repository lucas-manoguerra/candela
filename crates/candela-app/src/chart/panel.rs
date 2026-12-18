//! First app-owned chart workspace panel.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use candela_chart::{
    layout::LayoutOptions,
    render::{CandlePaint, CandlestickSceneBuilder, CandlestickStyle, Color, RenderScene, Stroke},
    scale::{PriceCoordinate, PriceTransform, ScreenCoordinate},
};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, Render, ScrollEvent, ScrollSource, Window,
    component::dock::{BasePanel, Panel, PanelEvent},
    div,
    prelude::*,
    px,
};

use super::{
    crosshair::ChartCrosshairState,
    crosshair_price_marker, crosshair_time_marker,
    drawings::{ChartDrawingState, DrawingTool},
    gpui_renderer,
    price_scale::{ChartPriceScaleState, ChartScrollInput},
    rsi_pane,
    viewport::{ChartViewportState, PlotBounds},
    workspace_data::ChartWorkspaceData,
};

pub(crate) const CHART_PANEL: &str = "CandelaChartWorkspace";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChartAxisVisibility {
    price: bool,
    time: bool,
}

impl Default for ChartAxisVisibility {
    fn default() -> Self {
        Self {
            price: true,
            time: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct PaneResizeDrag {
    start_y: f64,
    upper_height: f64,
    lower_height: f64,
}

pub(crate) struct ChartWorkspacePanel {
    focus_handle: FocusHandle,
    viewport_state: Rc<RefCell<ChartViewportState>>,
    price_scale_state: Rc<RefCell<ChartPriceScaleState>>,
    crosshair_state: Rc<RefCell<ChartCrosshairState>>,
    drawing_state: Rc<RefCell<ChartDrawingState>>,
    chart_data: Rc<RefCell<Option<ChartWorkspaceData>>>,
    axis_visibility: Rc<Cell<ChartAxisVisibility>>,
    pane_resize_drag: Option<PaneResizeDrag>,
    drawing_drag: bool,
}

impl ChartWorkspacePanel {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let chart_data = match ChartWorkspaceData::new_demo() {
            Ok(data) => Some(data),
            Err(error) => {
                tracing::error!(%error, "failed to initialize chart workspace data");
                None
            }
        };
        Self {
            focus_handle: cx.focus_handle(),
            viewport_state: Rc::new(RefCell::new(ChartViewportState::default())),
            price_scale_state: Rc::new(RefCell::new(ChartPriceScaleState::default())),
            crosshair_state: Rc::new(RefCell::new(ChartCrosshairState::default())),
            drawing_state: Rc::new(RefCell::new(ChartDrawingState::default())),
            chart_data: Rc::new(RefCell::new(chart_data)),
            axis_visibility: Rc::new(Cell::new(ChartAxisVisibility::default())),
            pane_resize_drag: None,
            drawing_drag: false,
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chart_data = Rc::clone(&self.chart_data);
        let series_label = chart_data
            .borrow()
            .as_ref()
            .map(|data| data.label().to_owned())
            .unwrap_or_else(|| "No se pudo inicializar el modelo del grafico".to_owned());
        let auto_scale_enabled = chart_data
            .borrow()
            .as_ref()
            .and_then(|data| data.price_scale_state().ok())
            .is_some_and(|state| state.is_auto_scale_enabled());
        let (ohlc_visible, rsi_visible) = chart_data
            .borrow()
            .as_ref()
            .map(|data| {
                (
                    data.is_series_visible(data.ohlc_handle()).unwrap_or(false),
                    data.is_series_visible(data.rsi_handle()).unwrap_or(false),
                )
            })
            .unwrap_or((false, false));
        let axis_visibility = self.axis_visibility.get();
        let axis_visibility_state = Rc::clone(&self.axis_visibility);
        let viewport_state = Rc::clone(&self.viewport_state);
        let price_scale_state = Rc::clone(&self.price_scale_state);
        let crosshair_state = Rc::clone(&self.crosshair_state);
        let drawing_state = Rc::clone(&self.drawing_state);
        let drawing_tool = drawing_state.borrow().tool();
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_xs().child(series_label))
                    .child(
                        div()
                            .text_xs()
                            .child("?")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    if this.viewport_state.borrow_mut().zoom_center(0.8) {
                                        cx.notify();
                                    }
                                }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child("+")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    if this.viewport_state.borrow_mut().zoom_center(1.25) {
                                        cx.notify();
                                    }
                                }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child("Ajustar gr?fico")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let fitted = this.viewport_state.borrow_mut().fit_content();
                                    let mut chart = this.chart_data.borrow_mut();
                                    let reset = chart
                                        .as_mut()
                                        .is_some_and(|data| data.reset_price_scale_auto_scale().is_ok());
                                    if fitted || reset {
                                        cx.notify();
                                    }
                                }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child(if drawing_tool == DrawingTool::HorizontalLine { "Horizontal line (active)" } else { "Horizontal line" })
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                this.drawing_state.borrow_mut().toggle_horizontal_line();
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().child(if drawing_tool == DrawingTool::TrendLine { "Trend line (active)" } else { "Trend line" }).on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| { this.drawing_state.borrow_mut().set_tool(DrawingTool::TrendLine); cx.notify(); })))
                    .child(div().text_xs().child(if drawing_tool == DrawingTool::Ray { "Ray (active)" } else { "Ray" }).on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| { this.drawing_state.borrow_mut().set_tool(DrawingTool::Ray); cx.notify(); })))
                    .child(div().text_xs().child(if drawing_tool == DrawingTool::Rectangle { "Rectangle (active)" } else { "Rectangle" }).on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| { this.drawing_state.borrow_mut().set_tool(DrawingTool::Rectangle); cx.notify(); })))
                    .child(div().text_xs().child("Deshacer dibujo").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| { if this.drawing_state.borrow_mut().undo() { cx.notify(); } })))
                    .child(div().text_xs().child("Rehacer").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| { if this.drawing_state.borrow_mut().redo() { cx.notify(); } })))
                    .child(div().text_xs().child("Eliminar seleccionado").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| { if this.drawing_state.borrow_mut().remove_selected() { cx.notify(); } })))
                    .child(
                        div()
                            .text_xs()
                            .child(if ohlc_visible { "Precio" } else { "Precio oculto" })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let mut chart = this.chart_data.borrow_mut();
                                    let Some(data) = chart.as_mut() else { return };
                                    let handle = data.ohlc_handle();
                                    let visible = data.is_series_visible(handle).unwrap_or(false);
                                    match data.set_series_visible(handle, !visible) {
                                        Ok(true) => cx.notify(),
                                        Ok(false) => {},
                                        Err(error) => tracing::warn!(%error, "failed to change price series visibility"),
                                    }
                                }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child(if auto_scale_enabled { "Auto" } else { "Restablecer escala" })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let mut chart = this.chart_data.borrow_mut();
                                    let Some(data) = chart.as_mut() else { return };
                                    match data.reset_price_scale_auto_scale() {
                                        Ok(()) => cx.notify(),
                                        Err(error) => tracing::warn!(%error, "failed to reset price autoscaling"),
                                    }
                                }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child(if axis_visibility.price { "Eje precio: ON" } else { "Eje precio: OFF" })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let mut visibility = this.axis_visibility.get();
                                    visibility.price = !visibility.price;
                                    this.axis_visibility.set(visibility);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child(if axis_visibility.time { "Eje tiempo: ON" } else { "Eje tiempo: OFF" })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let mut visibility = this.axis_visibility.get();
                                    visibility.time = !visibility.time;
                                    this.axis_visibility.set(visibility);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child(if rsi_visible { "RSI 14" } else { "RSI 14 oculto" })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    let mut chart = this.chart_data.borrow_mut();
                                    let Some(data) = chart.as_mut() else { return };
                                    let handle = data.rsi_handle();
                                    let visible = data.is_series_visible(handle).unwrap_or(false);
                                    match data.set_series_visible(handle, !visible) {
                                        Ok(true) => cx.notify(),
                                        Ok(false) => {},
                                        Err(error) => tracing::warn!(%error, "failed to change RSI series visibility"),
                                    }
                                }),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(gpui_renderer::render_scene(
                move |bounds, window, _cx| {
                    let mut chart_data = chart_data.borrow_mut();
                    let Some(chart_data) = chart_data.as_mut() else {
                        return RenderScene::new();
                    };
                    let mut state = viewport_state.borrow_mut();
                    let mut price_state = price_scale_state.borrow_mut();
                    let mut crosshair = crosshair_state.borrow_mut();
                    let mut drawings = drawing_state.borrow_mut();
                    build_demo_scene_with_text_measure(
                        CanvasGeometry {
                            width: f64::from(bounds.size.width),
                            height: f64::from(bounds.size.height),
                            origin_x: f64::from(bounds.origin.x),
                            origin_y: f64::from(bounds.origin.y),
                        },
                        &mut ChartSceneState {
                            data: chart_data,
                            viewport: &mut state,
                            price_scale: &mut price_state,
                            crosshair: &mut crosshair,
                            drawings: &mut drawings,
                            axis_visibility: axis_visibility_state.get(),
                        },
                        |content, size| {
                            gpui_renderer::measure_text_width(content, size, window).ok()
                        },
                    )
                },
            )))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    let x = f64::from(f32::from(event.position.x));
                    let y = f64::from(f32::from(event.position.y));
                    if let Some((divider_y, upper_height, lower_height)) = this.price_scale_state.borrow().divider_geometry()
                        && (y - divider_y).abs() <= 7.0 {
                        this.pane_resize_drag = Some(PaneResizeDrag { start_y: y, upper_height, lower_height });
                        cx.notify();
                        return;
                    }
                    if matches!(this.drawing_state.borrow().tool(), DrawingTool::TrendLine | DrawingTool::Ray | DrawingTool::Rectangle) {
                        let Some(bounds) = this.viewport_state.borrow().plot_bounds() else { return };
                        if !bounds.contains(x, y) { return; }
                        let (Some(scale), Some(viewport)) = (this.price_scale_state.borrow().scale(), this.viewport_state.borrow().viewport()) else { return; };
                        let Ok(screen) = ScreenCoordinate::new(x - bounds.x) else { return; };
                        let Ok(logical) = viewport.transform().screen_to_logical(screen) else { return; };
                        let Ok(coordinate) = PriceCoordinate::new(y - bounds.y) else { return; };
                        let Ok(price) = scale.coordinate_to_price(coordinate, &PriceTransform::normal()) else { return; };
                        if let Some(anchor) = super::drawing_geometry::DrawingAnchor::new(logical.get(), price) { this.drawing_state.borrow_mut().place_geometric_anchor(anchor); cx.notify(); }
                        return;
                    }
                    if this.drawing_state.borrow().tool() == DrawingTool::HorizontalLine {
                        let Some(bounds) = this.viewport_state.borrow().plot_bounds() else { return };
                        if !bounds.contains(x, y) { return; }
                        let Some(scale) = this.price_scale_state.borrow().scale() else { return };
                        let Ok(coordinate) = PriceCoordinate::new(y - bounds.y) else { return };
                        let Ok(price) = scale.coordinate_to_price(coordinate, &PriceTransform::normal()) else { return };
                        if this.drawing_state.borrow_mut().add_horizontal_line(price) { cx.notify(); }
                        return;
                    }
                    if let (Some(bounds), Some(scale)) = (this.viewport_state.borrow().plot_bounds(), this.price_scale_state.borrow().scale()) && bounds.contains(x, y) {
                        let changed = this.drawing_state.borrow_mut().select_nearest(y, bounds.y, &scale);
                        this.drawing_drag = this.drawing_state.borrow().has_selection();
                        if this.drawing_drag { this.drawing_state.borrow_mut().begin_edit(); }
                        if changed { cx.notify(); }
                        return;
                    }
                    let mut chart_data = this.chart_data.borrow_mut();
                    let Some(data) = chart_data.as_mut() else { return };
                    let Ok(price_state) = data.price_scale_state_mut() else { return };
                    if this.price_scale_state.borrow_mut().begin_drag(x, y, price_state) { cx.notify(); }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let x = f64::from(f32::from(event.position.x));
                let y = f64::from(f32::from(event.position.y));
                if event.pressed_button == Some(MouseButton::Left) {
                    if this.drawing_drag {
                        let Some(bounds) = this.viewport_state.borrow().plot_bounds() else { return };
                        let Some(scale) = this.price_scale_state.borrow().scale() else { return };
                        let Ok(coordinate) = PriceCoordinate::new(y - bounds.y) else { return };
                        let Ok(price) = scale.coordinate_to_price(coordinate, &PriceTransform::normal()) else { return };
                        if this.drawing_state.borrow_mut().update_selected_price(price) { cx.notify(); }
                        return;
                    }
                    if let Some(drag) = this.pane_resize_drag {
                        let delta_y = y - drag.start_y;
                        if delta_y.is_finite() && delta_y.abs() > f64::EPSILON {
                            let mut chart_data = this.chart_data.borrow_mut();
                            if let Some(data) = chart_data.as_mut() {
                                match data.resize_adjacent_panes(drag.upper_height, drag.lower_height, delta_y) {
                                    Ok((upper_height, lower_height)) => {
                                        this.pane_resize_drag = Some(PaneResizeDrag { start_y: y, upper_height, lower_height });
                                        cx.notify();
                                    }
                                    Err(error) => tracing::warn!(%error, "failed to resize chart panes"),
                                }
                            }
                        }
                        return;
                    }
                    let mut chart_data = this.chart_data.borrow_mut();
                    let Some(data) = chart_data.as_mut() else { return };
                    let Ok(price_state) = data.price_scale_state_mut() else { return };
                    let mut viewport = this.viewport_state.borrow_mut();
                    if this.price_scale_state.borrow_mut().drag_to(x, y, &mut viewport, price_state)
                    {
                        cx.notify();
                    }
                } else {
                    let viewport = this.viewport_state.borrow();
                    let price_scale = this.price_scale_state.borrow();
                    if let (Some(viewport), Some(scale)) =
                        (viewport.viewport(), price_scale.scale())
                        && this
                            .crosshair_state
                            .borrow_mut()
                            .update_pointer(x, y, &viewport, &scale)
                    {
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.drawing_drag { this.drawing_drag = false; cx.notify(); return; }
                    if this.pane_resize_drag.take().is_some() { cx.notify(); return; }
                    if !this.price_scale_state.borrow().has_active_drag() { return; }
                    let mut chart_data = this.chart_data.borrow_mut();
                    let Some(data) = chart_data.as_mut() else { return };
                    let Ok(price_state) = data.price_scale_state_mut() else { return };
                    let mut viewport = this.viewport_state.borrow_mut();
                    this.price_scale_state.borrow_mut().end_drag(&mut viewport, price_state);
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.drawing_drag { this.drawing_drag = false; cx.notify(); return; }
                    if this.pane_resize_drag.take().is_some() { cx.notify(); return; }
                    if !this.price_scale_state.borrow().has_active_drag() { return; }
                    let mut chart_data = this.chart_data.borrow_mut();
                    let Some(data) = chart_data.as_mut() else { return };
                    let Ok(price_state) = data.price_scale_state_mut() else { return };
                    let mut viewport = this.viewport_state.borrow_mut();
                    this.price_scale_state.borrow_mut().cancel_drag(&mut viewport, price_state);
                    cx.notify();
                }),
            )
            .on_mouse_exit(cx.listener(|this, _: &MouseExitEvent, _, cx| {
                this.pane_resize_drag = None;
                this.drawing_drag = false;
                let mut chart_data = this.chart_data.borrow_mut();
                if this.price_scale_state.borrow().has_active_drag()
                    && let Some(data) = chart_data.as_mut()
                    && let Ok(price_state) = data.price_scale_state_mut()
                {
                    let mut viewport = this.viewport_state.borrow_mut();
                    this.price_scale_state
                        .borrow_mut()
                        .cancel_drag(&mut viewport, price_state);
                }
                this.crosshair_state.borrow_mut().clear();
                cx.notify();
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(16.0));
                let precise = event.delta.precise() || event.source == ScrollSource::Touch;
                let x = f64::from(f32::from(event.position.x));
                let y = f64::from(f32::from(event.position.y));
                let mut chart_data = this.chart_data.borrow_mut();
                let Some(data) = chart_data.as_mut() else { return };
                let Ok(price_state) = data.price_scale_state_mut() else { return };
                let mut viewport = this.viewport_state.borrow_mut();
                let changed = this.price_scale_state.borrow_mut().scroll(ChartScrollInput::new(x, y, f64::from(f32::from(delta.x)), f64::from(f32::from(delta.y)), precise), &mut viewport, price_state);
                if changed {
                    cx.notify();
                }
            }))
    }
}

#[derive(Clone, Copy)]
struct CanvasGeometry {
    width: f64,
    height: f64,
    origin_x: f64,
    origin_y: f64,
}

struct ChartSceneState<'a> {
    data: &'a mut ChartWorkspaceData,
    viewport: &'a mut ChartViewportState,
    price_scale: &'a mut ChartPriceScaleState,
    crosshair: &'a mut ChartCrosshairState,
    drawings: &'a mut ChartDrawingState,
    axis_visibility: ChartAxisVisibility,
}

#[cfg(test)]
/// Test-friendly scene builder with deterministic approximate text metrics.
/// Production rendering uses GPUI-shaped metrics through the measured variant.
fn build_demo_scene(
    width: f64,
    height: f64,
    canvas_x: f64,
    canvas_y: f64,
    viewport_state: &mut ChartViewportState,
    price_scale_state: &mut ChartPriceScaleState,
    crosshair_state: &mut ChartCrosshairState,
) -> RenderScene {
    let mut data = ChartWorkspaceData::new_demo().expect("demo chart data is valid");
    build_demo_scene_with_text_measure(
        CanvasGeometry {
            width,
            height,
            origin_x: canvas_x,
            origin_y: canvas_y,
        },
        &mut ChartSceneState {
            data: &mut data,
            viewport: viewport_state,
            price_scale: price_scale_state,
            crosshair: crosshair_state,
            drawings: &mut ChartDrawingState::default(),
            axis_visibility: ChartAxisVisibility::default(),
        },
        |content, size| Some(content.chars().count() as f64 * size * 0.6),
    )
}

/// Build a responsive candlestick scene from domain data and the current viewport.
/// Invalid data, viewport state, or too-small bounds produce an empty scene.
fn build_demo_scene_with_text_measure(
    geometry: CanvasGeometry,
    state: &mut ChartSceneState<'_>,
    mut measure_text: impl FnMut(&str, f64) -> Option<f64>,
) -> RenderScene {
    let CanvasGeometry {
        width,
        height,
        origin_x,
        origin_y,
    } = geometry;
    let mut scene = RenderScene::new();
    if !width.is_finite() || !height.is_finite() || width < 180.0 || height < 120.0 {
        return scene;
    }

    if !matches!(
        state.data.consume_viewport_changes(state.viewport),
        Ok(true)
    ) {
        tracing::warn!("chart viewport could not consume chart data changes");
        return scene;
    }
    let visibility_invalidation = state.data.consume_visibility_changes();
    if !visibility_invalidation.is_empty() {
        tracing::debug!(?visibility_invalidation, "chart series visibility changed");
    }
    let domain = state.data.shared_time_domain().clone();

    let Ok(layout_options) = LayoutOptions::new(48.0, 24.0, 6.0) else {
        return scene;
    };
    let layout_options = layout_options
        .with_price_axis_visible(state.axis_visibility.price)
        .with_time_axis_visible(state.axis_visibility.time);
    let Ok(layout) = state.data.compute_layout(width, height, layout_options) else {
        return scene;
    };
    let Some(price_pane) = layout.panes().first() else {
        return scene;
    };
    let Some(rsi_pane) = layout.panes().get(1) else {
        return scene;
    };
    let Some(last_index) = domain.last_index() else {
        return scene;
    };

    let plot = price_pane.plot();
    let plot_bounds = PlotBounds {
        x: origin_x + plot.x(),
        y: origin_y + plot.y(),
        width: plot.width(),
        height: plot.height(),
    };
    let axis = price_pane.price_axis();
    let axis_bounds = PlotBounds {
        x: origin_x + axis.x(),
        y: origin_y + axis.y(),
        width: axis.width(),
        height: axis.height(),
    };
    if !state.viewport.update_plot(plot_bounds, last_index) {
        return scene;
    }
    if let Err(error) = state
        .data
        .recalculate_price_scale_auto_ranges(state.viewport)
    {
        tracing::warn!(%error, "failed to recalculate chart price scales");
        return scene;
    }
    let rsi_plot_bounds = PlotBounds {
        x: origin_x + rsi_pane.plot().x(),
        y: origin_y + rsi_pane.plot().y(),
        width: rsi_pane.plot().width(),
        height: rsi_pane.plot().height(),
    };
    let price_pane_bounds = price_pane.bounds();
    let rsi_pane_bounds = rsi_pane.bounds();
    let divider_upper_bounds = PlotBounds {
        x: origin_x + price_pane_bounds.x(),
        y: origin_y + price_pane_bounds.y(),
        width: price_pane_bounds.width(),
        height: price_pane_bounds.height(),
    };
    let divider_lower_bounds = PlotBounds {
        x: origin_x + rsi_pane_bounds.x(),
        y: origin_y + rsi_pane_bounds.y(),
        width: rsi_pane_bounds.width(),
        height: rsi_pane_bounds.height(),
    };
    if !state
        .price_scale
        .update_divider_geometry(divider_upper_bounds, divider_lower_bounds)
    {
        return scene;
    }
    if (state.price_scale.geometry_changed(plot_bounds, axis_bounds)
        || state
            .price_scale
            .secondary_geometry_changed(Some(rsi_plot_bounds)))
        && state.price_scale.has_active_drag()
    {
        let Ok(price_state) = state.data.price_scale_state_mut() else {
            return scene;
        };
        state.price_scale.cancel_drag(state.viewport, price_state);
    }
    let value_scale = {
        let Ok(price_state) = state.data.price_scale_state() else {
            return scene;
        };
        if !state
            .price_scale
            .update_geometry(plot_bounds, axis_bounds, price_state)
        {
            return scene;
        }
        if !state
            .price_scale
            .update_secondary_geometry(Some(rsi_plot_bounds))
        {
            return scene;
        }
        state.crosshair.update_secondary_geometry(rsi_plot_bounds);
        state.price_scale.scale()
    };
    let Some(value_scale) = value_scale else {
        return scene;
    };
    let Some(viewport) = state.viewport.viewport() else {
        return scene;
    };
    let horizontal = viewport.transform();

    state.crosshair.update_geometry(plot_bounds, &domain);
    if let Err(error) = super::axes::append_chart_axes(
        &mut scene,
        super::axes::ChartAxesInput {
            layout: &layout,
            price_pane,
            rsi_pane,
            price_scale: value_scale,
            rsi_price_range: state
                .data
                .rsi_price_scale_state()
                .ok()
                .and_then(|scale| scale.range()),
            viewport,
            domain: &domain,
        },
        &mut measure_text,
    ) {
        tracing::warn!(%error, "failed to compose chart axes and grid");
    }

    let Ok(bullish_wick) = Stroke::new(Color::rgba(34, 197, 94, 255), 1.0) else {
        return scene;
    };
    let Ok(bearish_wick) = Stroke::new(Color::rgba(239, 68, 68, 255), 1.0) else {
        return scene;
    };
    let bullish = CandlePaint::new(Color::rgba(34, 197, 94, 255), None, bullish_wick);
    let bearish = CandlePaint::new(Color::rgba(239, 68, 68, 255), None, bearish_wick);
    let Ok(style) = CandlestickStyle::new(bullish, bearish, 0.7, 2.0) else {
        return scene;
    };
    if state
        .data
        .is_series_visible(state.data.ohlc_handle())
        .unwrap_or(false)
        && CandlestickSceneBuilder::append(
            &mut scene,
            price_pane,
            state.data.ohlc_series(),
            state.data.ohlc_index_map(),
            horizontal,
            &value_scale,
            &PriceTransform::normal(),
            style,
            1,
        )
        .is_err()
    {
        return RenderScene::new();
    }

    state
        .drawings
        .append_scene(&mut scene, price_pane, &value_scale, horizontal);

    let crosshair_index = state
        .crosshair
        .location()
        .map(|location| location.horizontal().logical_index());
    if state
        .data
        .is_series_visible(state.data.rsi_handle())
        .unwrap_or(false)
    {
        let Ok(rsi_price_state) = state.data.rsi_price_scale_state() else {
            tracing::warn!("RSI price scale is unavailable");
            return RenderScene::new();
        };
        if let Err(error) = rsi_pane::append(
            &mut scene,
            rsi_pane,
            state.data.rsi_series(),
            state.data.rsi_index_map(),
            rsi_price_state,
            horizontal,
            crosshair_index,
        ) {
            tracing::warn!(%error, "failed to compose the RSI indicator pane");
            return RenderScene::new();
        }
    }
    if state
        .data
        .is_series_visible(state.data.ohlc_handle())
        .unwrap_or(false)
    {
        state
            .crosshair
            .append_scene(&mut scene, price_pane, &viewport, &value_scale);
    }
    if let Some(location) = state.crosshair.location() {
        if state
            .data
            .is_series_visible(state.data.ohlc_handle())
            .unwrap_or(false)
            && let Some(price) = state.crosshair.price_location()
        {
            let price_location =
                candela_chart::interaction::CrosshairLocation::new(location.horizontal(), price);
            if state.axis_visibility.price {
                crosshair_price_marker::append(
                    &mut scene,
                    price_pane,
                    price_location,
                    &value_scale,
                    &mut measure_text,
                );
            }
        }
        if state.axis_visibility.time {
            crosshair_time_marker::append(
                &mut scene,
                &layout,
                location,
                &viewport,
                &mut measure_text,
            );
        }
    }
    scene
}

#[cfg(test)]
mod demo_scene_tests {
    use super::*;

    fn build_scene(width: f64, height: f64) -> RenderScene {
        build_demo_scene(
            width,
            height,
            0.0,
            0.0,
            &mut ChartViewportState::default(),
            &mut ChartPriceScaleState::default(),
            &mut ChartCrosshairState::default(),
        )
    }

    fn build_scene_with_axis_visibility(
        width: f64,
        height: f64,
        axis_visibility: ChartAxisVisibility,
    ) -> RenderScene {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        build_demo_scene_with_text_measure(
            CanvasGeometry {
                width,
                height,
                origin_x: 0.0,
                origin_y: 0.0,
            },
            &mut ChartSceneState {
                data: &mut data,
                viewport: &mut ChartViewportState::default(),
                price_scale: &mut ChartPriceScaleState::default(),
                crosshair: &mut ChartCrosshairState::default(),
                drawings: &mut ChartDrawingState::default(),
                axis_visibility,
            },
            |content, size| Some(content.chars().count() as f64 * size * 0.5),
        )
    }

    fn build_scene_with_data(
        data: &mut ChartWorkspaceData,
        viewport: &mut ChartViewportState,
        price_scale: &mut ChartPriceScaleState,
        crosshair: &mut ChartCrosshairState,
    ) -> RenderScene {
        build_demo_scene_with_text_measure(
            CanvasGeometry {
                width: 720.0,
                height: 420.0,
                origin_x: 0.0,
                origin_y: 0.0,
            },
            &mut ChartSceneState {
                data,
                viewport,
                price_scale,
                crosshair,
                drawings: &mut ChartDrawingState::default(),
                axis_visibility: ChartAxisVisibility::default(),
            },
            |content, size| Some(content.chars().count() as f64 * size * 0.5),
        )
    }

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
    fn chart_model_visibility_controls_market_and_indicator_composition() {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        let ohlc = data.ohlc_handle();
        let rsi = data.rsi_handle();
        assert!(data.set_series_visible(ohlc, false).unwrap());
        let mut viewport = ChartViewportState::default();
        let mut price = ChartPriceScaleState::default();
        let mut crosshair = ChartCrosshairState::default();
        let scene = build_scene_with_data(&mut data, &mut viewport, &mut price, &mut crosshair);
        assert!(!scene.commands().iter().any(|command| matches!(
            command.primitive(),
            candela_chart::render::Primitive::Polygon { .. }
        )));
        assert!(scene.commands().iter().any(|command| matches!(
            command.primitive(),
            candela_chart::render::Primitive::Text { content, .. } if content == "RSI 14"
        )));

        assert!(data.set_series_visible(rsi, false).unwrap());
        let mut viewport = ChartViewportState::default();
        let mut price = ChartPriceScaleState::default();
        let mut crosshair = ChartCrosshairState::default();
        let scene = build_scene_with_data(&mut data, &mut viewport, &mut price, &mut crosshair);
        assert!(!scene.commands().iter().any(|command| matches!(
            command.primitive(),
            candela_chart::render::Primitive::Text { content, .. } if content == "RSI 14"
        )));
    }

    #[test]
    fn demo_series_label_identifies_the_domain_fixture_as_non_live() {
        let data = ChartWorkspaceData::new_demo().unwrap();
        let label = data.label();
        assert!(label.contains("DEMO"));
        assert!(label.contains("no son precios reales"));
        assert!(label.contains("DEMO-USD"));
        assert!(label.contains("1 día"));
    }

    #[test]
    fn demo_scene_contains_bullish_and_bearish_candlestick_bodies() {
        let scene = build_scene(640.0, 360.0);
        let bullish = scene.commands().iter().any(|command| {
            matches!(
                command.primitive(),
                candela_chart::render::Primitive::Rectangle {
                    fill: Some(fill),
                    ..
                } if *fill == Color::rgba(34, 197, 94, 255)
            )
        });
        let bearish = scene.commands().iter().any(|command| {
            matches!(
                command.primitive(),
                candela_chart::render::Primitive::Rectangle {
                    fill: Some(fill),
                    ..
                } if *fill == Color::rgba(239, 68, 68, 255)
            )
        });

        assert!(bullish, "demo scene should include bullish candle bodies");
        assert!(bearish, "demo scene should include bearish candle bodies");
    }

    #[test]
    fn demo_scene_is_deterministic() {
        let first = build_scene(640.0, 360.0);
        let second = build_scene(640.0, 360.0);

        assert!(!first.commands().is_empty());
        assert_eq!(signature(&first), signature(&second));
    }

    #[test]
    fn demo_scene_geometry_tracks_available_dimensions() {
        let compact = build_scene(640.0, 360.0);
        let expanded = build_scene(900.0, 500.0);

        assert!(!compact.commands().is_empty());
        assert!(!expanded.commands().is_empty());
        assert!(max_x(&expanded) > max_x(&compact));
        assert!(max_y(&expanded) > max_y(&compact));
    }

    #[test]
    fn demo_scene_changes_when_the_horizontal_viewport_changes() {
        let mut state = ChartViewportState::default();
        let mut price_state = ChartPriceScaleState::default();
        let mut crosshair = ChartCrosshairState::default();
        let first = build_demo_scene(
            640.0,
            360.0,
            0.0,
            0.0,
            &mut state,
            &mut price_state,
            &mut crosshair,
        );
        let anchor_x = 48.0 + (640.0 - 48.0 - 24.0) / 2.0;

        assert!(state.zoom_at(anchor_x, 1.35));
        let second = build_demo_scene(
            640.0,
            360.0,
            0.0,
            0.0,
            &mut state,
            &mut price_state,
            &mut crosshair,
        );

        assert!(!first.commands().is_empty());
        assert!(!second.commands().is_empty());
        assert_ne!(signature(&first), signature(&second));
    }

    #[test]
    fn demo_scene_changes_when_the_vertical_price_range_changes() {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        let mut viewport = ChartViewportState::default();
        let mut price = ChartPriceScaleState::default();
        let mut crosshair = ChartCrosshairState::default();
        let first = build_scene_with_data(&mut data, &mut viewport, &mut price, &mut crosshair);
        let price_state = data.price_scale_state_mut().unwrap();
        assert!(price.begin_drag(610.0, 120.0, price_state));
        assert!(price.drag_to(610.0, 105.0, &mut viewport, price_state));
        price.end_drag(&mut viewport, price_state);
        let second = build_scene_with_data(&mut data, &mut viewport, &mut price, &mut crosshair);
        assert!(!first.commands().is_empty());
        assert!(!second.commands().is_empty());
        assert_ne!(signature(&first), signature(&second));
    }

    #[test]
    fn invalid_and_too_small_bounds_produce_empty_scenes() {
        assert!(build_scene(0.0, 0.0).commands().is_empty());
        assert!(build_scene(160.0, 400.0).commands().is_empty());
        assert!(build_scene(f64::NAN, 400.0).commands().is_empty());
        assert!(build_scene(400.0, f64::INFINITY).commands().is_empty());
    }

    #[test]
    fn rsi_pane_renders_identity_and_threshold_guides() {
        let scene = build_scene(720.0, 420.0);
        let labels = scene
            .commands()
            .iter()
            .filter_map(|command| match command.primitive() {
                candela_chart::render::Primitive::Text { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();

        assert!(labels.contains(&"RSI 14"));
        assert!(labels.contains(&"0"));
        assert!(labels.contains(&"50"));
        assert!(labels.contains(&"100"));
        assert!(labels.contains(&"30"));
        assert!(labels.contains(&"70"));
        assert!(labels.iter().any(|label| label.starts_with("2025-")));
        assert!(
            labels
                .iter()
                .filter(|label| label.parse::<f64>().is_ok())
                .count()
                > 2,
            "the price axis should contribute formatted numeric labels"
        );
    }

    #[test]
    fn price_and_time_axes_can_be_hidden_independently_without_losing_plot_space() {
        let price_hidden = build_scene_with_axis_visibility(
            720.0,
            420.0,
            ChartAxisVisibility {
                price: false,
                time: true,
            },
        );
        let price_hidden_labels = price_hidden
            .commands()
            .iter()
            .filter_map(|command| match command.primitive() {
                candela_chart::render::Primitive::Text { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(
            !price_hidden_labels
                .iter()
                .any(|label| label.ends_with(".00"))
        );
        assert!(
            price_hidden_labels
                .iter()
                .any(|label| label.starts_with("2025-"))
        );
        assert!(price_hidden_labels.contains(&"RSI 14"));
        assert!(price_hidden.commands().iter().any(|command| {
            matches!(
                command.primitive(),
                candela_chart::render::Primitive::Line { .. }
            )
        }));

        let time_hidden = build_scene_with_axis_visibility(
            720.0,
            420.0,
            ChartAxisVisibility {
                price: true,
                time: false,
            },
        );
        let time_hidden_labels = time_hidden
            .commands()
            .iter()
            .filter_map(|command| match command.primitive() {
                candela_chart::render::Primitive::Text { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(
            time_hidden_labels
                .iter()
                .any(|label| label.ends_with(".00"))
        );
        assert!(
            !time_hidden_labels
                .iter()
                .any(|label| label.starts_with("2025-"))
        );
        assert!(time_hidden_labels.contains(&"RSI 14"));

        let default_options = LayoutOptions::new(48.0, 24.0, 6.0).unwrap();
        let price_hidden_options = default_options.with_price_axis_visible(false);
        let time_hidden_options = default_options.with_time_axis_visible(false);
        let data = ChartWorkspaceData::new_demo().unwrap();
        let default_layout = data.compute_layout(720.0, 420.0, default_options).unwrap();
        let price_hidden_layout = data
            .compute_layout(720.0, 420.0, price_hidden_options)
            .unwrap();
        let time_hidden_layout = data
            .compute_layout(720.0, 420.0, time_hidden_options)
            .unwrap();

        assert!(
            price_hidden_layout.panes()[0].plot().width()
                > default_layout.panes()[0].plot().width()
        );
        assert_eq!(
            price_hidden_layout.time_axis().height(),
            default_layout.time_axis().height()
        );
        assert_eq!(
            time_hidden_layout.panes()[0].plot().width(),
            default_layout.panes()[0].plot().width()
        );
        assert_eq!(time_hidden_layout.time_axis().height(), 0.0);
    }

    #[test]
    fn short_demo_history_keeps_rsi_in_warmup_without_fabricated_line() {
        let scene = build_scene(720.0, 420.0);

        assert!(scene.commands().iter().all(|command| {
            !matches!(
                command.primitive(),
                candela_chart::render::Primitive::Polyline { .. }
            )
        }));
    }

    #[test]
    fn lower_rsi_pane_does_not_capture_price_scale_gestures() {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        let last_index = data.shared_time_domain().last_index().unwrap();
        let options = LayoutOptions::new(48.0, 24.0, 6.0).unwrap();
        let layout = data.compute_layout(720.0, 420.0, options).unwrap();
        let price_pane = &layout.panes()[0];
        let rsi_pane = &layout.panes()[1];
        let price_plot = price_pane.plot();
        let price_axis = price_pane.price_axis();
        let plot_bounds = PlotBounds {
            x: price_plot.x(),
            y: price_plot.y(),
            width: price_plot.width(),
            height: price_plot.height(),
        };
        let axis_bounds = PlotBounds {
            x: price_axis.x(),
            y: price_axis.y(),
            width: price_axis.width(),
            height: price_axis.height(),
        };
        let mut viewport = ChartViewportState::default();
        assert!(viewport.update_plot(plot_bounds, last_index));
        data.recalculate_price_scale_auto_ranges(&viewport).unwrap();
        let mut price_scale = ChartPriceScaleState::default();
        let price_state = data.price_scale_state_mut().unwrap();
        assert!(price_scale.update_geometry(plot_bounds, axis_bounds, price_state));
        let initial_scale = price_scale.scale();

        let rsi_plot = rsi_pane.plot();
        let rsi_axis = rsi_pane.price_axis();
        assert!(!price_scale.begin_drag(rsi_plot.x() + 8.0, rsi_plot.y() + 8.0, price_state));
        assert!(!price_scale.begin_drag(rsi_axis.x() + 8.0, rsi_axis.y() + 8.0, price_state));
        assert!(!price_scale.scroll(
            ChartScrollInput::new(rsi_plot.x() + 8.0, rsi_plot.y() + 8.0, 0.0, 12.0, true),
            &mut viewport,
            price_state
        ));
        assert_eq!(price_scale.scale(), initial_scale);
    }
}
