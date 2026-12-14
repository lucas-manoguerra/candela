#![allow(clippy::module_name_repetitions)]

use gpui::{
    Context, IntoElement, Render, Window,
    component::button::{Button, ButtonVariants},
    div,
    prelude::*,
};

/// Native application root. Feature modules will be composed here as they land.
pub(crate) struct CandelaShell;

impl Render for CandelaShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .items_center()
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
                            .child("Espacio de gráficos")
                            .child("Selecciona un instrumento para comenzar el análisis."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child("Datos de mercado: desconectados"),
            )
    }
}
