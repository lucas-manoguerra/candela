//! App-owned GPUI integration for the renderer-neutral chart API.

pub(crate) use candela_chart::render::RenderScene;

mod axes;
mod crosshair;
mod crosshair_price_marker;
mod crosshair_time_marker;
mod demo_market_series;
mod drawings;
mod gpui_renderer;
mod indicator_series;
mod market_series;
mod pane_resize;
mod panel;
mod price_scale;
mod rsi_pane;
mod viewport;
mod workspace_data;

pub(crate) use panel::{CHART_PANEL, ChartWorkspacePanel};
#[allow(dead_code)]
// Public geometry foundation is wired into the drawing state in the next integration block.
pub mod drawing_geometry;
