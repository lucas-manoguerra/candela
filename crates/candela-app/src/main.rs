#![forbid(unsafe_code)]

mod shell;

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

    gpui::application()
        .with_assets(gpui::assets::Assets)
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            gpui::init(cx);
            gpui::open_window(gpui::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| shell::CandelaShell::new(window, cx))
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
