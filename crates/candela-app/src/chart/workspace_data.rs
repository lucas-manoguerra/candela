//! Persistent chart-owned market and indicator data for the workspace panel.

use candela_chart::{
    chart::{ChartError, ChartModel, PriceScaleId, SeriesHandle, SeriesKind, SeriesValueKind},
    data::{DataError, SeriesBuffer, SeriesIndexMap, SharedTimeDomain},
    layout::{ChartLayout, LayoutOptions, PaneSpec},
    render::ChartVisibilityInvalidation,
    scale::{PriceScaleRange, PriceScaleState, TimeScale, TimeScaleError},
    values::{FiniteValue, Ohlc},
};
use thiserror::Error;

use super::{
    demo_market_series,
    indicator_series::{IndicatorProjectionError, project_relative_strength_index},
    market_series::{MarketChartSeries, MarketSeriesProjectionError, project_market_bar_series},
    viewport::ChartViewportState,
};

const RSI_PERIOD: usize = 14;
const INITIAL_RSI_MIN: f64 = 0.0;
const INITIAL_RSI_MAX: f64 = 100.0;
const DEMO_PRICE_MIN_MOVE: f64 = 0.01;

/// Owns semantic series state and revision-keyed renderer snapshots for one chart.
/// ChartModel is authoritative; buffers below are immutable paint caches rebuilt only
/// after a committed data revision, never during a canvas paint.
/// The shared-domain snapshot is refreshed with those caches, avoiding a full-domain clone per frame.
pub(crate) struct ChartWorkspaceData {
    chart: ChartModel,
    ohlc_series: SeriesHandle,
    rsi_series: SeriesHandle,
    price_scale_id: PriceScaleId,
    rsi_price_scale_id: PriceScaleId,
    shared_time_domain_cache: SharedTimeDomain,
    ohlc_render_cache: SeriesBuffer<Ohlc>,
    ohlc_index_map: SeriesIndexMap,
    rsi_render_cache: SeriesBuffer<FiniteValue>,
    rsi_index_map: SeriesIndexMap,
    label: String,
    last_viewport_revision: u64,
    last_visibility_revision: u64,
    rendered_data_revision: u64,
}

impl ChartWorkspaceData {
    pub(crate) fn new_demo() -> Result<Self, ChartWorkspaceDataError> {
        let source = demo_market_series::build_demo_market_series()
            .map_err(|error| ChartWorkspaceDataError::DemoSource(error.to_string()))?;
        let projected = project_market_bar_series(&source)?;
        let label = series_label(&projected);
        let observations = projected.ohlc_observations().observations().to_vec();

        let mut chart = ChartModel::new()?;
        let primary_pane = chart.panes().primary_pane();
        chart.set_pane_spec(PaneSpec::new(primary_pane, 3.0, 84.0).map_err(ChartError::Layout)?)?;
        let rsi_pane = chart.add_pane(1.0, 48.0)?;
        let ohlc_series = chart.add_series(SeriesKind::Candlestick, SeriesValueKind::Ohlc)?;
        chart.set_ohlc_data(ohlc_series, observations)?;
        let price_scale_id = chart
            .price_scales()
            .scale_for_series(ohlc_series)
            .map_err(ChartError::PriceScale)?;
        let rsi_series = chart.add_series(SeriesKind::Line, SeriesValueKind::Scalar)?;
        chart.move_series_to_pane(rsi_series, rsi_pane)?;
        let rsi_scale_id = chart
            .price_scales()
            .scale_for_series(rsi_series)
            .map_err(ChartError::PriceScale)?;
        chart.price_scale_state_mut(rsi_scale_id)?.set_manual_range(
            PriceScaleRange::new(INITIAL_RSI_MIN, INITIAL_RSI_MAX)
                .expect("the initial RSI range is valid"),
        );
        let rsi = project_relative_strength_index(
            chart
                .data()
                .ohlc_data(ohlc_series.series_id())
                .ok_or(ChartWorkspaceDataError::MissingOhlcSeries)?,
            RSI_PERIOD,
        )?;
        chart.set_scalar_data(rsi_series, rsi.observations().to_vec())?;

        let shared_time_domain_cache = chart.data().shared_time_domain().clone();
        let empty_ohlc = SeriesBuffer::<Ohlc>::new();
        let empty_rsi = SeriesBuffer::<FiniteValue>::new();
        let empty_ohlc_index_map = SeriesIndexMap::new(&empty_ohlc, &shared_time_domain_cache)?;
        let empty_rsi_index_map = SeriesIndexMap::new(&empty_rsi, &shared_time_domain_cache)?;
        let mut data = Self {
            last_viewport_revision: chart.data_revision(),
            last_visibility_revision: chart.visibility_revision(),
            rendered_data_revision: u64::MAX,
            chart,
            ohlc_series,
            rsi_series,
            price_scale_id,
            rsi_price_scale_id: rsi_scale_id,
            shared_time_domain_cache,
            ohlc_render_cache: empty_ohlc,
            ohlc_index_map: empty_ohlc_index_map,
            rsi_render_cache: empty_rsi,
            rsi_index_map: empty_rsi_index_map,
            label,
        };
        data.refresh_render_cache()?;
        Ok(data)
    }

    pub(crate) fn label(&self) -> &str {
        &self.label
    }

    pub(crate) fn ohlc_series(&self) -> &SeriesBuffer<Ohlc> {
        &self.ohlc_render_cache
    }

    pub(crate) fn ohlc_index_map(&self) -> &SeriesIndexMap {
        &self.ohlc_index_map
    }

    pub(crate) fn rsi_series(&self) -> &SeriesBuffer<FiniteValue> {
        &self.rsi_render_cache
    }

    pub(crate) fn rsi_index_map(&self) -> &SeriesIndexMap {
        &self.rsi_index_map
    }

    pub(crate) fn shared_time_domain(&self) -> &SharedTimeDomain {
        &self.shared_time_domain_cache
    }

    pub(crate) fn recalculate_price_scale_auto_ranges(
        &mut self,
        viewport: &ChartViewportState,
    ) -> Result<bool, ChartWorkspaceDataError> {
        self.refresh_render_cache()?;
        let Some(horizontal) = viewport.viewport() else {
            return Ok(false);
        };
        let time_scale = TimeScale::new(&self.shared_time_domain_cache, &horizontal)?;
        let visible_series = self.chart.visible_series_in_order().collect::<Vec<_>>();
        let updates = self.chart.recalculate_price_scale_auto_ranges(
            &time_scale,
            &visible_series,
            DEMO_PRICE_MIN_MOVE,
            0.0,
        )?;
        Ok(!updates.is_empty())
    }

    pub(crate) fn compute_layout(
        &self,
        width: f64,
        height: f64,
        options: LayoutOptions,
    ) -> Result<ChartLayout, ChartWorkspaceDataError> {
        self.chart
            .compute_layout(width, height, options)
            .map_err(ChartWorkspaceDataError::Chart)
    }

    pub(crate) fn is_series_visible(&self, handle: SeriesHandle) -> Result<bool, ChartError> {
        self.chart.is_series_visible(handle)
    }

    pub(crate) fn set_series_visible(
        &mut self,
        handle: SeriesHandle,
        visible: bool,
    ) -> Result<bool, ChartError> {
        self.chart.set_series_visible(handle, visible)
    }

    pub(crate) fn ohlc_handle(&self) -> SeriesHandle {
        self.ohlc_series
    }

    pub(crate) fn rsi_handle(&self) -> SeriesHandle {
        self.rsi_series
    }

    pub(crate) fn reset_price_scale_auto_scale(&mut self) -> Result<(), ChartWorkspaceDataError> {
        self.price_scale_state_mut()?.reset_auto_scale();
        Ok(())
    }

    pub(crate) fn price_scale_state(&self) -> Result<&PriceScaleState, ChartWorkspaceDataError> {
        Ok(self
            .chart
            .price_scales()
            .scale(self.price_scale_id)
            .map(|scale| scale.state())
            .map_err(ChartError::PriceScale)?)
    }

    pub(crate) fn rsi_price_scale_state(
        &self,
    ) -> Result<&PriceScaleState, ChartWorkspaceDataError> {
        Ok(self
            .chart
            .price_scales()
            .scale(self.rsi_price_scale_id)
            .map(|scale| scale.state())
            .map_err(ChartError::PriceScale)?)
    }

    pub(crate) fn price_scale_state_mut(
        &mut self,
    ) -> Result<&mut PriceScaleState, ChartWorkspaceDataError> {
        self.chart
            .price_scale_state_mut(self.price_scale_id)
            .map_err(ChartWorkspaceDataError::Chart)
    }

    /// Applies retained chart-domain transitions to the app-owned viewport.
    /// Journal overflow triggers a safe reset to the current shared-domain base.
    pub(crate) fn consume_viewport_changes(
        &mut self,
        viewport: &mut ChartViewportState,
    ) -> Result<bool, ChartWorkspaceDataError> {
        self.refresh_render_cache()?;
        let batch = self.chart.data_changes_since(self.last_viewport_revision);
        if batch.changes().is_empty() && !batch.history_truncated() {
            return Ok(true);
        }

        let current_last_index = self.chart.data().shared_time_domain().last_index();
        if !viewport.apply_data_changes(&batch, current_last_index) {
            return Ok(false);
        }

        self.last_viewport_revision = batch.current_revision();
        Ok(true)
    }

    /// Converts semantic visibility transitions into a renderer work plan.
    /// The cursor advances only after the deterministic plan has been built.
    pub(crate) fn consume_visibility_changes(&mut self) -> ChartVisibilityInvalidation {
        let batch = self
            .chart
            .visibility_changes_since(self.last_visibility_revision);
        let invalidation = ChartVisibilityInvalidation::from_visibility_changes(&batch);
        self.last_visibility_revision = batch.current_revision();
        invalidation
    }

    fn refresh_render_cache(&mut self) -> Result<(), ChartWorkspaceDataError> {
        let revision = self.chart.data_revision();
        if revision == self.rendered_data_revision {
            return Ok(());
        }
        let ohlc = self
            .chart
            .data()
            .ohlc_data(self.ohlc_series.series_id())
            .ok_or(ChartWorkspaceDataError::MissingOhlcSeries)?
            .to_vec();
        if self.ohlc_render_cache.observations() != ohlc.as_slice() {
            let rsi = project_relative_strength_index(&ohlc, RSI_PERIOD)?;
            self.chart
                .set_scalar_data(self.rsi_series, rsi.observations().to_vec())?;
        }
        let domain = self.chart.data().shared_time_domain().clone();
        let rsi = self
            .chart
            .data()
            .scalar_data(self.rsi_series.series_id())
            .ok_or(ChartWorkspaceDataError::MissingRsiSeries)?;

        self.ohlc_render_cache.replace_all(ohlc)?;
        self.rsi_render_cache.replace_all(rsi.to_vec())?;
        self.ohlc_index_map = SeriesIndexMap::new(&self.ohlc_render_cache, &domain)?;
        self.rsi_index_map = SeriesIndexMap::new(&self.rsi_render_cache, &domain)?;
        self.shared_time_domain_cache = domain;
        self.rendered_data_revision = self.chart.data_revision();
        Ok(())
    }
}

fn series_label(projected: &MarketChartSeries) -> String {
    let fallback = "Datos de demostración · serie sintética, no representa precios en vivo";
    let instrument = projected
        .instrument_id()
        .as_str()
        .strip_prefix("instrument:")
        .unwrap_or_else(|| projected.instrument_id().as_str());
    let timeframe = projected
        .timeframe()
        .as_calendar()
        .map(|interval| {
            let unit = if interval.count() == 1 {
                "día"
            } else {
                "días"
            };
            format!("{} {unit}", interval.count())
        })
        .unwrap_or_else(|| "timeframe desconocido".to_owned());
    format!("{fallback} · {instrument} · {timeframe}")
}

#[derive(Debug, Error)]
pub(crate) enum ChartWorkspaceDataError {
    #[error("could not create demo market series: {0}")]
    DemoSource(String),
    #[error(transparent)]
    Projection(#[from] MarketSeriesProjectionError),
    #[error(transparent)]
    Chart(#[from] ChartError),
    #[error(transparent)]
    Data(#[from] DataError),
    #[error(transparent)]
    Indicator(#[from] IndicatorProjectionError),
    #[error(transparent)]
    TimeScale(#[from] TimeScaleError),
    #[error("chart OHLC series is unavailable")]
    MissingOhlcSeries,
    #[error("chart RSI series is unavailable")]
    MissingRsiSeries,
}

#[cfg(test)]
mod tests {
    use super::super::viewport::PlotBounds;
    use super::*;
    use candela_chart::data::Observation;

    #[test]
    fn initializes_chart_owned_market_and_indicator_series_once() {
        let data = ChartWorkspaceData::new_demo().unwrap();

        assert_eq!(data.chart.series_count(), 2);
        assert_eq!(
            data.chart.series(data.ohlc_series).unwrap().kind(),
            SeriesKind::Candlestick
        );
        assert_eq!(
            data.chart.series(data.rsi_series).unwrap().kind(),
            SeriesKind::Line
        );

        assert_eq!(
            data.chart.pane_for_series(data.ohlc_series).unwrap(),
            data.chart.panes().primary_pane()
        );
        assert_ne!(
            data.chart.pane_for_series(data.ohlc_series).unwrap(),
            data.chart.pane_for_series(data.rsi_series).unwrap()
        );
        assert_eq!(
            data.chart
                .price_scales()
                .scale(data.price_scale_id)
                .unwrap()
                .state()
                .range(),
            None
        );
        let rsi_scale_id = data
            .chart
            .price_scales()
            .scale_for_series(data.rsi_series)
            .unwrap();
        assert_eq!(
            data.chart
                .price_scales()
                .scale(rsi_scale_id)
                .unwrap()
                .state()
                .range(),
            Some(PriceScaleRange::new(INITIAL_RSI_MIN, INITIAL_RSI_MAX).unwrap())
        );
        assert_eq!(data.shared_time_domain().len(), data.ohlc_series().len());
        assert_eq!(
            data.ohlc_index_map().observation_count(),
            data.ohlc_series().len()
        );
        assert_eq!(data.rsi_series().len(), data.ohlc_series().len());
        assert_eq!(data.shared_time_domain().len(), data.ohlc_series().len());
        assert_eq!(
            data.rsi_index_map().observation_count(),
            data.rsi_series().len()
        );
        assert!(data.label().contains("no representa precios en vivo"));
    }

    #[test]
    fn auto_ranges_follow_visible_viewport_and_reuse_unchanged_inputs() {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        let last_index = data.shared_time_domain().last_index().unwrap();
        let mut viewport = ChartViewportState::default();
        assert!(viewport.update_plot(
            PlotBounds {
                x: 0.0,
                y: 0.0,
                width: 720.0,
                height: 420.0,
            },
            last_index,
        ));
        assert!(data.recalculate_price_scale_auto_ranges(&viewport).unwrap());
        let range = data.price_scale_state().unwrap().range().unwrap();
        assert!(range.max() > range.min());
        assert!(!data.recalculate_price_scale_auto_ranges(&viewport).unwrap());
        assert_eq!(data.price_scale_state().unwrap().range(), Some(range));
    }

    #[test]
    fn resetting_manual_price_range_restores_chart_owned_autoscaling() {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        let last_index = data.shared_time_domain().last_index().unwrap();
        let mut viewport = ChartViewportState::default();
        assert!(viewport.update_plot(
            PlotBounds {
                x: 0.0,
                y: 0.0,
                width: 720.0,
                height: 420.0,
            },
            last_index,
        ));
        data.recalculate_price_scale_auto_ranges(&viewport).unwrap();
        let automatic_range = data.price_scale_state().unwrap().range().unwrap();
        data.price_scale_state_mut()
            .unwrap()
            .set_manual_range(PriceScaleRange::new(1.0, 2.0).unwrap());
        assert_eq!(
            data.price_scale_state().unwrap().range(),
            Some(PriceScaleRange::new(1.0, 2.0).unwrap())
        );
        data.reset_price_scale_auto_scale().unwrap();
        assert!(data.price_scale_state().unwrap().is_auto_scale_enabled());
        assert!(data.recalculate_price_scale_auto_ranges(&viewport).unwrap());
        assert_eq!(
            data.price_scale_state().unwrap().range(),
            Some(automatic_range)
        );
    }

    #[test]
    fn render_caches_refresh_only_from_chart_owned_data_revisions() {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        let mut observations = data
            .chart
            .data()
            .ohlc_data(data.ohlc_series.series_id())
            .unwrap()
            .to_vec();
        let time = observations[0].time();
        observations[0] =
            Observation::value(time, Ohlc::new(40.0, 45.0, 38.0, 42.0).unwrap()).unwrap();
        data.chart
            .set_ohlc_data(data.ohlc_series, observations)
            .unwrap();
        data.refresh_render_cache().unwrap();
        assert_eq!(
            data.ohlc_series().observations()[0]
                .value_ref()
                .unwrap()
                .close(),
            42.0
        );
        assert_eq!(data.rsi_series().len(), data.ohlc_series().len());
        assert_eq!(data.shared_time_domain().len(), data.ohlc_series().len());
        assert_eq!(data.rendered_data_revision, data.chart.data_revision());
    }

    #[test]
    fn visibility_cursor_is_independent_from_data_and_keeps_series_identity() {
        let mut data = ChartWorkspaceData::new_demo().unwrap();
        let data_revision = data.chart.data_revision();
        let visibility_revision = data.chart.visibility_revision();

        assert!(data.set_series_visible(data.rsi_handle(), false).unwrap());
        let invalidation = data.consume_visibility_changes();

        assert_eq!(data.chart.data_revision(), data_revision);
        assert_eq!(invalidation.from_revision(), visibility_revision);
        assert_eq!(invalidation.to_revision(), visibility_revision + 1);
        assert_eq!(invalidation.affected_series(), &[data.rsi_handle()]);
        assert!(invalidation.price_scale());
        assert!(!invalidation.time_scale());
        assert!(invalidation.grid());
        assert!(invalidation.crosshair());
        assert!(!data.is_series_visible(data.rsi_handle()).unwrap());
    }
}
