#![forbid(unsafe_code)]

mod chart;
pub mod market_data;
mod shell;
mod workspace;

use anyhow::Result;
use gpui::{App, AppContext, TaskExt};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    let _chart_api: Option<chart::RenderScene> = None;
    initialize_observability()?;
    info!(
        component = "desktop",
        "Starting Candela native desktop application"
    );

    let persistence = workspace::WorkspacePersistence::open();
    let (market_data_status, market_catalog_runtime) =
        match market_data::catalog_runtime::start_embedded_market_catalog() {
            Ok(runtime) => {
                let status =
                    market_data::status::MarketDataStatus::Catalog(runtime.initial_readiness());
                info!(
                    readiness = ?runtime.initial_readiness(),
                    "Canonical market catalog runtime started"
                );
                (status, Some(runtime))
            }
            Err(error) => {
                error!(
                    %error,
                    "Canonical market reference data bootstrap failed; market discovery remains disabled"
                );
                (market_data::status::MarketDataStatus::BootstrapFailed, None)
            }
        };
    // Keep the owner alive for the full desktop application lifetime. Its worker
    // is independent of GPUI and all catalog commands use its bounded queue.
    let _market_catalog_runtime = market_catalog_runtime;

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
                        market_data_status,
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
