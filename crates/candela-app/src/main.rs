#![forbid(unsafe_code)]

mod shell;
mod workspace;

use anyhow::Result;
use gpui::{App, AppContext, TaskExt};
use tracing::info;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    initialize_observability()?;
    info!(
        component = "desktop",
        "Starting Candela native desktop application"
    );

    let persistence = workspace::WorkspacePersistence::open();

    gpui::application()
        .with_assets(gpui::assets::Assets)
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            gpui::init(cx);
            let restored_state = persistence.restored_state.clone();
            let store = persistence.store.clone();
            let generation = persistence.generation.clone();

            gpui::open_window(gpui::WindowOptions::default(), cx, move |window, cx| {
                cx.new(|cx| {
                    shell::CandelaShell::new(
                        window,
                        cx,
                        restored_state,
                        store,
                        generation,
                    )
                })
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });

    Ok(())
}

fn initialize_observability() -> Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .try_init()
        .map_err(anyhow::Error::msg)?;

    Ok(())
}
