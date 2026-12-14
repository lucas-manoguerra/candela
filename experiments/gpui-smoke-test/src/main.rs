#![forbid(unsafe_code)]

use std::rc::Rc;

use gpui::{
    App, AppContext, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Window,
    component::dock::{
        BasePanel, DockArea, DockLayout, DockSkin, Panel, PanelEvent, panel_handle,
    },
    div,
    prelude::*,
};

struct SmokePanel {
    focus_handle: FocusHandle,
}

impl BasePanel for SmokePanel {
    fn panel_name(&self) -> &'static str {
        "CandelaSmokePanel"
    }
}

impl Panel for SmokePanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Candela workspace"
    }
}

impl EventEmitter<PanelEvent> for SmokePanel {}

impl Focusable for SmokePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SmokePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .items_center()
            .justify_center()
            .child("GPUI Kit Dock panel mounted successfully")
    }
}

struct SmokeWorkspace {
    dock_area: gpui::Entity<DockArea>,
    _dock_skin: Rc<DockSkin>,
}

impl SmokeWorkspace {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (dock_area, dock_skin) = DockSkin::dock_area("candela-smoke-dock", Some(1), window, cx);
        let panel = cx.new(|cx| SmokePanel {
            focus_handle: cx.focus_handle(),
        });
        let center = DockLayout::v_split()
            .child(DockLayout::tabs().panel_view(panel_handle(panel), cx), None);

        dock_area.update(cx, |area, cx| area.set_center(center, window, cx));

        Self {
            dock_area,
            _dock_skin: dock_skin,
        }
    }
}

impl Render for SmokeWorkspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.dock_area.clone())
    }
}

fn main() {
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx: &mut App| {
            gpui::init(cx);
            gpui::open_window(gpui::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| SmokeWorkspace::new(window, cx))
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}
