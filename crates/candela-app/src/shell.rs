#![allow(clippy::module_name_repetitions)]

use gpui::{
    Context, IntoElement, Render, Subscription, Window,
    component::{
        button::{Button, ButtonVariants},
        theme::Theme,
    },
    div,
    prelude::*,
};

/// Native application root. Feature modules will be composed here as they land.
#[derive(Default)]
pub(crate) struct CandelaShell {
    _appearance_subscription: Option<Subscription>,
}

impl Render for CandelaShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self._appearance_subscription.is_none() {
            Theme::sync_system_appearance(Some(window), cx);
            self._appearance_subscription = Some(window.observe_window_appearance(|window, cx| {
                Theme::sync_system_appearance(Some(window), cx)
            }));
        }

        let theme = Theme::global(cx);

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                div()
                    .flex()
                    .items_center()
                    .bg(theme.title_bar)
                    .text_color(theme.foreground)
                    .child("Candela")
                    .child("  ·  Terminal de análisis")
                    .child(
                        Button::new("instrument-search")
                            .primary()
                            .label("Buscar instrumento"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .bg(theme.sidebar)
                            .text_color(theme.sidebar_foreground)
                            .child("Lista de seguimiento")
                            .child("Los instrumentos aparecerán aquí."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .bg(theme.background)
                            .text_color(theme.foreground)
                            .child("Espacio de gráficos")
                            .child("Selecciona un instrumento para comenzar el análisis."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .bg(theme.status_bar)
                    .text_color(theme.foreground)
                    .child("Datos de mercado: desconectados"),
            )
    }
}
