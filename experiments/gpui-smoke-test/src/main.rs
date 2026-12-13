#![forbid(unsafe_code)]

use gpui::{App, Context, IntoElement, Render, Window, div, prelude::*};

struct SmokeTest;

impl Render for SmokeTest {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .child("Candela · GPUI cross-platform smoke test")
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(gpui::WindowOptions::default(), |_, cx| {
            cx.new(|_| SmokeTest)
        })
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}
