//! App-owned GPUI integration for the renderer-neutral chart API.

pub(crate) use candela_chart::render::RenderScene;

mod gpui_renderer;
#[allow(dead_code)]
mod market_series;
mod panel;

pub(crate) use panel::{CHART_PANEL, ChartWorkspacePanel};
