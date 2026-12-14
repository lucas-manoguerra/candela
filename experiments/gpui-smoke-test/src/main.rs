#![forbid(unsafe_code)]

use gpui::{App, AppContext, Context, IntoElement, Render, TaskExt, Window, component::label::Label, div, prelude::*};

struct SmokeTest;

impl Render for SmokeTest {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .child(Label::new("Candela · GPUI Kit cross-platform smoke test"))
    }
}

fn main() {
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx: &mut App| {
            gpui::init(cx);
            gpui::open_window(gpui::WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| SmokeTest)
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}
