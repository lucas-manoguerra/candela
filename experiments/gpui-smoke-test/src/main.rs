#![forbid(unsafe_code)]

use gpui::{App, Application, Context, Window, div, prelude::*};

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
    Application::new().run(|cx: &mut App| {
        cx.open_window(gpui::WindowOptions::default(), |_, cx| {
            cx.new(|_| SmokeTest)
        })
        .expect("failed to open the GPUI smoke-test window");

        cx.activate(true);
    });
}
