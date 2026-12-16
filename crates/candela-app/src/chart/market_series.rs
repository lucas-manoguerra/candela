//! Pure projection from exact domain market bars into chart presentation data.
//!
//! The domain series remains the source of truth. The chart projection converts
//! exact OHLC prices to finite binary floating-point values only at this
//! application-owned presentation boundary.

use candela_chart::{
    data::{DataError, Observation, SeriesBuffer, SeriesIndexMap, SharedTimeDomain},
    time::{CalendarDate, TimePoint, UtcTimestamp},
    values::Ohlc as ChartOhlc,
};
use candela_domain::{
    instrument::InstrumentId,
    market_calendar::TradingDate,
    market_data::{BarTime, MarketBarSeries},
    timeframe::Timeframe,
};

/// Chart-ready view of one domain market-bar series.
///
/// The projection retains all four OHLC values for candlestick rendering.
pub(crate) struct MarketChartSeries {
    instrument_id: InstrumentId,
    timeframe: Timeframe,
    ohlc_observations: SeriesBuffer<ChartOhlc>,
    shared_time_domain: SharedTimeDomain,
    index_map: SeriesIndexMap,
}

impl MarketChartSeries {
    pub(crate) fn instrument_id(&self) -> &InstrumentId {
        &self.instrument_id
    }

    pub(crate) const fn timeframe(&self) -> Timeframe {
        self.timeframe
    }

    pub(crate) fn ohlc_observations(&self) -> &SeriesBuffer<ChartOhlc> {
        &self.ohlc_observations
    }

    pub(crate) fn shared_time_domain(&self) -> &SharedTimeDomain {
        &self.shared_time_domain
    }

    pub(crate) fn index_map(&self) -> &SeriesIndexMap {
        &self.index_map
    }
}

/// Errors raised while translating validated domain values to chart values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MarketSeriesProjectionError {
    InvalidUtcTimestamp,
    InvalidTradingDate,
    InvalidChartValue,
    ChartData(DataError),
}

/// Projects OHLC values and exact time coordinates from a domain series.
///
/// UTC nanoseconds are preserved without conversion through milliseconds.
/// Trading dates remain date-only values with no implied timezone. Empty
/// input produces an empty chart series, empty shared domain, and empty map.
pub(crate) fn project_market_bar_series(
    source: &MarketBarSeries,
) -> Result<MarketChartSeries, MarketSeriesProjectionError> {
    let mut ohlc_observations = Vec::with_capacity(source.len());
    let mut time_points = Vec::with_capacity(source.len());

    for bar in source.bars() {
        let time = match bar.time() {
            BarTime::UtcTimestamp(timestamp) => TimePoint::UtcTimestamp(
                UtcTimestamp::from_unix_nanoseconds(timestamp.as_unix_nanoseconds())
                    .map_err(|_| MarketSeriesProjectionError::InvalidUtcTimestamp)?,
            ),
            BarTime::TradingDate(date) => TimePoint::CalendarDate(map_trading_date(date)?),
        };

        // This is the only lossy numeric conversion in the projection. The
        // chart representation is presentation data; the domain retains exact
        // decimal OHLC values as the source of truth.
        let values = bar.values().ohlc();
        let open = values.open().to_f64_lossy();
        let high = values.high().to_f64_lossy();
        let low = values.low().to_f64_lossy();
        let close = values.close().to_f64_lossy();
        let chart_ohlc = ChartOhlc::new(open, high, low, close).map_err(map_chart_data_error)?;
        let observation =
            Observation::value(time, chart_ohlc).map_err(MarketSeriesProjectionError::ChartData)?;

        time_points.push(time);
        ohlc_observations.push(observation);
    }

    let mut chart_ohlc_series = SeriesBuffer::new();
    chart_ohlc_series
        .replace_all(ohlc_observations)
        .map_err(MarketSeriesProjectionError::ChartData)?;

    let shared_time_domain = SharedTimeDomain::from_time_points(time_points)
        .map_err(MarketSeriesProjectionError::ChartData)?;
    let index_map = SeriesIndexMap::new(&chart_ohlc_series, &shared_time_domain)
        .map_err(MarketSeriesProjectionError::ChartData)?;

    Ok(MarketChartSeries {
        instrument_id: source.instrument_id().clone(),
        timeframe: source.timeframe(),
        ohlc_observations: chart_ohlc_series,
        shared_time_domain,
        index_map,
    })
}

fn map_chart_data_error(error: DataError) -> MarketSeriesProjectionError {
    if error == DataError::NonFiniteValue {
        MarketSeriesProjectionError::InvalidChartValue
    } else {
        MarketSeriesProjectionError::ChartData(error)
    }
}

fn map_trading_date(date: TradingDate) -> Result<CalendarDate, MarketSeriesProjectionError> {
    let year =
        u16::try_from(date.year()).map_err(|_| MarketSeriesProjectionError::InvalidTradingDate)?;
    CalendarDate::new(year, date.month(), date.day())
        .map_err(|_| MarketSeriesProjectionError::InvalidTradingDate)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use candela_chart::data::LogicalIndex;
    use candela_domain::market_data::{MarketBar, MarketTimestamp, Ohlc, Ohlcv, Price, Volume};

    use super::*;

    fn price(value: &str) -> Price {
        value.parse().unwrap()
    }

    fn bar(time: BarTime, close: &str) -> MarketBar {
        let close = price(close);
        let ohlc = Ohlc::new(close, close, close, close).unwrap();
        MarketBar::new(time, Ohlcv::new(ohlc, Volume::zero()))
    }

    fn ohlc_bar(time: BarTime) -> MarketBar {
        let ohlc = Ohlc::new(price("10"), price("14"), price("8"), price("12")).unwrap();
        MarketBar::new(time, Ohlcv::new(ohlc, Volume::zero()))
    }

    fn instrument() -> InstrumentId {
        InstrumentId::new("instrument:BTC-USD").unwrap()
    }

    fn fixed_timeframe() -> Timeframe {
        Timeframe::fixed(Duration::from_secs(60)).unwrap()
    }

    #[test]
    fn projects_utc_series_without_losing_nanoseconds_or_order() {
        let first = MarketTimestamp::from_unix_nanoseconds(-1).unwrap();
        let second = MarketTimestamp::from_unix_nanoseconds(1_735_689_600_123_456_789).unwrap();
        let source = MarketBarSeries::from_bars(
            instrument(),
            fixed_timeframe(),
            vec![
                ohlc_bar(BarTime::UtcTimestamp(first)),
                bar(BarTime::UtcTimestamp(second), "0.1"),
            ],
        )
        .unwrap();

        let projected = project_market_bar_series(&source).unwrap();

        assert_eq!(projected.instrument_id().as_str(), "instrument:BTC-USD");
        assert_eq!(projected.timeframe(), fixed_timeframe());
        assert_eq!(projected.ohlc_observations().len(), 2);
        let first_ohlc = projected.ohlc_observations().observations()[0]
            .value_ref()
            .unwrap();
        assert_eq!(first_ohlc.open(), 10.0);
        assert_eq!(first_ohlc.high(), 14.0);
        assert_eq!(first_ohlc.low(), 8.0);
        assert_eq!(first_ohlc.close(), 12.0);
        assert_eq!(
            projected.ohlc_observations().observations()[0].time(),
            TimePoint::UtcTimestamp(UtcTimestamp::from_unix_nanoseconds(-1).unwrap())
        );
        assert_eq!(
            projected.ohlc_observations().observations()[1].time(),
            TimePoint::UtcTimestamp(
                UtcTimestamp::from_unix_nanoseconds(1_735_689_600_123_456_789).unwrap()
            )
        );

        assert_eq!(
            projected.index_map().logical_index_for_observation(0),
            Some(LogicalIndex::new(0))
        );
        assert_eq!(
            projected.index_map().logical_index_for_observation(1),
            Some(LogicalIndex::new(1))
        );
        assert_eq!(
            projected
                .index_map()
                .observation_index_at(LogicalIndex::new(1)),
            Some(1)
        );
        assert_eq!(projected.shared_time_domain().len(), 2);
        assert_eq!(
            projected.shared_time_domain().time_at(LogicalIndex::new(0)),
            Some(TimePoint::UtcTimestamp(
                UtcTimestamp::from_unix_nanoseconds(-1).unwrap()
            ))
        );
        assert_eq!(
            projected.shared_time_domain().time_at(LogicalIndex::new(1)),
            Some(TimePoint::UtcTimestamp(
                UtcTimestamp::from_unix_nanoseconds(1_735_689_600_123_456_789).unwrap()
            ))
        );
        assert_eq!(
            projected
                .index_map()
                .observation_index_at(LogicalIndex::new(0)),
            Some(0)
        );
    }

    #[test]
    fn projects_trading_dates_without_assigning_a_timezone() {
        let first = TradingDate::new(2024, 2, 28).unwrap();
        let second = TradingDate::new(2024, 2, 29).unwrap();
        let timeframe =
            Timeframe::calendar(1, candela_domain::timeframe::CalendarUnit::Day).unwrap();
        let source = MarketBarSeries::from_bars(
            instrument(),
            timeframe,
            vec![
                bar(BarTime::TradingDate(first), "10.5"),
                bar(BarTime::TradingDate(second), "11.25"),
            ],
        )
        .unwrap();

        let projected = project_market_bar_series(&source).unwrap();

        assert_eq!(projected.timeframe(), timeframe);
        assert_eq!(
            projected.ohlc_observations().observations()[0].time(),
            TimePoint::CalendarDate(CalendarDate::new(2024, 2, 28).unwrap())
        );
        assert_eq!(
            projected.ohlc_observations().observations()[1].time(),
            TimePoint::CalendarDate(CalendarDate::new(2024, 2, 29).unwrap())
        );
        assert_eq!(
            projected.shared_time_domain().domain(),
            Some(candela_chart::time::TimeDomain::CalendarDate)
        );
        assert_eq!(projected.index_map().observation_count(), 2);
    }

    #[test]
    fn empty_domain_series_projects_to_empty_chart_structures() {
        let source = MarketBarSeries::new(instrument(), fixed_timeframe());

        let projected = project_market_bar_series(&source).unwrap();

        assert!(projected.ohlc_observations().is_empty());
        assert!(projected.shared_time_domain().is_empty());
        assert!(projected.index_map().is_empty());
        assert_eq!(projected.instrument_id().as_str(), "instrument:BTC-USD");
    }
}
