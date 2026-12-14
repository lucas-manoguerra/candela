#![allow(clippy::module_name_repetitions)]

use std::rc::Rc;

use gpui::{
    App, AppContext, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    Subscription, Window,
    component::{
        button::{Button, ButtonVariants},
        dock::{
            BasePanel, DockArea, DockLayout, DockPlacement, DockSkin, Panel, PanelEvent,
            panel_handle,
        },
        theme::Theme,
    },
    div,
    prelude::*,
};

/// A small native workspace panel. Feature-specific behavior will be composed
/// into these panels without coupling it to the application shell.
struct WorkspacePanel {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    focus_handle: FocusHandle,
}

impl WorkspacePanel {
    fn new(
        name: &'static str,
        title: &'static str,
        description: &'static str,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            name,
            title,
            description,
            focus_handle: cx.focus_handle(),
        }
    }
}

impl BasePanel for WorkspacePanel {
    fn panel_name(&self) -> &'static str {
        self.name
    }
}

impl Panel for WorkspacePanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.title
    }
}

impl EventEmitter<PanelEvent> for WorkspacePanel {}

impl Focusable for WorkspacePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for WorkspacePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(self.title)
            .child(self.description)
    }
}

/// Native application root. The dock owns workspace composition and panel
/// interactions; the shell owns only application-level chrome.
pub(crate) struct CandelaShell {
    dock_area: gpui::Entity<DockArea>,
    _dock_skin: Rc<DockSkin>,
    _appearance_subscription: Option<Subscription>,
}

impl CandelaShell {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (dock_area, dock_skin) =
            DockSkin::dock_area("candela-workspace", Some(1), window, cx);

        let chart = cx.new(|cx| {
            WorkspacePanel::new(
                "CandelaChartWorkspace",
                "Espacio de gráficos",
                "Selecciona un instrumento para comenzar el análisis.",
                cx,
            )
        });
        let watchlist = cx.new(|cx| {
            WorkspacePanel::new(
                "CandelaWatchlist",
                "Lista de seguimiento",
                "Tus instrumentos favoritos aparecerán aquí.",
                cx,
            )
        });
        let details = cx.new(|cx| {
            WorkspacePanel::new(
                "CandelaInstrumentDetails",
                "Información del instrumento",
                "Los datos y propiedades del instrumento seleccionado aparecerán aquí.",
                cx,
            )
        });

        dock_area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::v_split()
                    .child(DockLayout::tabs().panel_view(panel_handle(chart), cx), None),
                window,
                cx,
            );

            area.set_dock(
                DockPlacement::Left,
                DockLayout::v_split()
                    .child(DockLayout::tabs().panel_view(panel_handle(watchlist), cx), None),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Left, px(260.), window, cx);

            area.set_dock(
                DockPlacement::Right,
                DockLayout::v_split()
                    .child(DockLayout::tabs().panel_view(panel_handle(details), cx), None),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Right, px(280.), window, cx);
        });

        Self {
            dock_area,
            _dock_skin: dock_skin,
            _appearance_subscription: None,
        }
    }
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
                    .gap_3()
                    .px_3()
                    .py_2()
                    .bg(theme.title_bar)
                    .text_color(theme.foreground)
                    .child("Candela")
                    .child("· Terminal de análisis")
                    .child(
                        Button::new("instrument-search")
                            .primary()
                            .label("Buscar instrumento"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.dock_area.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .px_3()
                    .py_1()
                    .bg(theme.status_bar)
                    .text_color(theme.foreground)
                    .child("Datos de mercado: desconectados"),
            )
    }
}
