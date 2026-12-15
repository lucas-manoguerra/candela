//! App-owned GPUI integration for the renderer-neutral chart API.

pub(crate) use candela_chart::render::RenderScene;

mod crosshair;
mod crosshair_price_marker;
mod crosshair_time_marker;
mod demo_market_series;
mod gpui_renderer;
mod market_series;
mod panel;
mod price_scale;
mod viewport;

pub(crate) use panel::{CHART_PANEL, ChartWorkspacePanel};
