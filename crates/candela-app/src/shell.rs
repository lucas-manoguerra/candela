#![allow(clippy::module_name_repetitions)]

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use candela_storage::SqliteWorkspaceStateStore;
use gpui::{
    App, AppContext, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    Subscription, Window,
    component::{
        button::{Button, ButtonVariants},
        dock::{
            BasePanel, DockArea, DockAreaState, DockEvent, DockLayout, DockPlacement, DockSkin,
            Panel, PanelEvent, panel_handle, register_panel,
        },
        theme::Theme,
    },
    div,
    prelude::*,
    px,
};
use tracing::{error, info, warn};

const CHART_PANEL: &str = "CandelaChartWorkspace";
const WATCHLIST_PANEL: &str = "CandelaWatchlist";
const DETAILS_PANEL: &str = "CandelaInstrumentDetails";
const WORKSPACE_ID: &str = "default";
const WORKSPACE_SCHEMA_VERSION: u32 = 1;
const DOCK_LAYOUT_VERSION: usize = 1;
const AUTOSAVE_DEBOUNCE: Duration = Duration::from_millis(750);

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

fn register_workspace_panels(cx: &mut App) {
    register_panel(cx, CHART_PANEL, |_, _, cx| {
        panel_handle(cx.new(|cx| {
            WorkspacePanel::new(
                CHART_PANEL,
                "Espacio de gráficos",
                "Selecciona un instrumento para comenzar el análisis.",
                cx,
            )
        }))
    });
    register_panel(cx, WATCHLIST_PANEL, |_, _, cx| {
        panel_handle(cx.new(|cx| {
            WorkspacePanel::new(
                WATCHLIST_PANEL,
                "Lista de seguimiento",
                "Tus instrumentos favoritos aparecerán aquí.",
                cx,
            )
        }))
    });
    register_panel(cx, DETAILS_PANEL, |_, _, cx| {
        panel_handle(cx.new(|cx| {
            WorkspacePanel::new(
                DETAILS_PANEL,
                "Información del instrumento",
                "Los datos y propiedades del instrumento seleccionado aparecerán aquí.",
                cx,
            )
        }))
    });
}

/// Native application root. The dock owns workspace composition and panel
/// interactions; the shell owns only application-level chrome.
pub(crate) struct CandelaShell {
    dock_area: gpui::Entity<DockArea>,
    _dock_skin: Rc<DockSkin>,
    _appearance_subscription: Option<Subscription>,
    store: Option<Arc<Mutex<SqliteWorkspaceStateStore>>>,
    generation: Arc<AtomicU64>,
}

impl CandelaShell {
    pub(crate) fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        restored_state: Option<DockAreaState>,
        store: Option<Arc<Mutex<SqliteWorkspaceStateStore>>>,
        generation: Arc<AtomicU64>,
    ) -> Self {
        register_workspace_panels(cx);
        let (dock_area, dock_skin) =
            DockSkin::dock_area("candela-workspace", Some(DOCK_LAYOUT_VERSION), window, cx);

        Self::install_default_layout(&dock_area, window, cx);

        let mut store = store;
        if let Some(state) = restored_state
            && let Err(error) = dock_area.update(cx, |area, cx| area.load(state, window, cx))
        {
            warn!(
                %error,
                "Could not restore workspace layout; preserving the saved snapshot and keeping the default layout"
            );
            // A snapshot can be valid JSON and still be rejected by GPUI (for
            // example, when a panel factory or layout invariant is incompatible).
            // Reinstall the known-good layout and disable writes for this session
            // so the failed snapshot is not silently replaced.
            Self::install_default_layout(&dock_area, window, cx);
            store = None;
        }

        let mut shell = Self {
            dock_area: dock_area.clone(),
            _dock_skin: dock_skin,
            _appearance_subscription: None,
            store,
            generation,
        };

        cx.subscribe_in(
            &dock_area,
            window,
            |this, dock_area, event: &DockEvent, window, cx| {
                if matches!(event, DockEvent::LayoutChanged) {
                    this.schedule_workspace_save(dock_area, window, cx);
                }
            },
        )
        .detach();

        cx.on_app_quit({
            let dock_area = dock_area.clone();
            let store = shell.store.clone();
            let generation = shell.generation.clone();
            move |_, cx| {
                generation.fetch_add(1, Ordering::AcqRel);
                let snapshot = store.as_ref().and_then(|store| {
                    let state = dock_area.read(cx).dump(cx);
                    match serde_json::to_string(&state) {
                        Ok(json) => Some((Arc::clone(store), json)),
                        Err(error) => {
                            error!(%error, "Could not serialize final workspace state");
                            None
                        }
                    }
                });

                async move {
                    if let Some((store, json)) = snapshot {
                        save_snapshot(&store, WORKSPACE_ID, WORKSPACE_SCHEMA_VERSION, &json, None);
                    }
                }
            }
        })
        .detach();

        if shell.store.is_some() {
            shell.schedule_workspace_save(&dock_area, window, cx);
        }

        shell
    }

    fn install_default_layout(
        dock_area: &gpui::Entity<DockArea>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chart = cx.new(|cx| {
            WorkspacePanel::new(
                CHART_PANEL,
                "Espacio de gráficos",
                "Selecciona un instrumento para comenzar el análisis.",
                cx,
            )
        });
        let watchlist = cx.new(|cx| {
            WorkspacePanel::new(
                WATCHLIST_PANEL,
                "Lista de seguimiento",
                "Tus instrumentos favoritos aparecerán aquí.",
                cx,
            )
        });
        let details = cx.new(|cx| {
            WorkspacePanel::new(
                DETAILS_PANEL,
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
                DockLayout::v_split().child(
                    DockLayout::tabs().panel_view(panel_handle(watchlist), cx),
                    None,
                ),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Left, px(260.), window, cx);
            area.set_dock(
                DockPlacement::Right,
                DockLayout::v_split().child(
                    DockLayout::tabs().panel_view(panel_handle(details), cx),
                    None,
                ),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Right, px(280.), window, cx);
        });
    }

    fn schedule_workspace_save(
        &mut self,
        dock_area: &gpui::Entity<DockArea>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let generation = self.generation.clone();
        let ticket = generation.fetch_add(1, Ordering::AcqRel) + 1;
        let dock_area = dock_area.clone();

        cx.spawn_in(window, async move |this, window| {
            window.background_executor().timer(AUTOSAVE_DEBOUNCE).await;

            if generation.load(Ordering::Acquire) != ticket {
                return;
            }

            let _ = this.update_in(window, |_, _, cx| {
                let state = dock_area.read(cx).dump(cx);
                match serde_json::to_string(&state) {
                    Ok(json) => {
                        let generation = generation.clone();
                        cx.background_executor()
                            .spawn(async move {
                                if generation.load(Ordering::Acquire) == ticket {
                                    save_snapshot(
                                        &store,
                                        WORKSPACE_ID,
                                        WORKSPACE_SCHEMA_VERSION,
                                        &json,
                                        Some((generation.clone(), ticket)),
                                    );
                                }
                            })
                            .detach();
                    }
                    Err(error) => error!(%error, "Could not serialize workspace state"),
                }
            });
        })
        .detach();
    }
}

fn save_snapshot(
    store: &Arc<Mutex<SqliteWorkspaceStateStore>>,
    workspace_id: &str,
    schema_version: u32,
    json: &str,
    expected_generation: Option<(Arc<AtomicU64>, u64)>,
) {
    let result = store
        .lock()
        .map_err(|error| error.to_string())
        .and_then(|mut store| {
            if let Some((generation, expected)) = expected_generation
                && generation.load(Ordering::Acquire) != expected
            {
                return Ok(None);
            }

            store
                .save(workspace_id, schema_version, json)
                .map(Some)
                .map_err(|error| error.to_string())
        });

    match result {
        Ok(Some(revision)) => info!(revision, "Persisted workspace layout"),
        Ok(None) => {}
        Err(error) => error!(%error, "Could not persist workspace layout"),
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
            .child(div().flex_1().min_h_0().child(self.dock_area.clone()))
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
