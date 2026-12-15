//! App-owned GPUI integration for the renderer-neutral chart API.

pub(crate) use candela_chart::render::RenderScene;

mod demo_market_series;
mod gpui_renderer;
mod market_series;
mod panel;

pub(crate) use panel::{CHART_PANEL, ChartWorkspacePanel};
