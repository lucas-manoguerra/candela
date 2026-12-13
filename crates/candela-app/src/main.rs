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

    gpui_platform::application()
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            gpui_component::init(cx);

            cx.open_window(gpui::WindowOptions::default(), |window, cx| {
                let view = cx.new(|_| shell::CandelaShell);
                cx.new(|cx| gpui_component::Root::new(view, window, cx))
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
