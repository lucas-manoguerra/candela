//! Deterministic, domain-typed sample market bars for the chart workspace demo.

use anyhow::Result;
use candela_domain::{
    instrument::InstrumentId,
    market_calendar::TradingDate,
    market_data::{BarTime, MarketBar, MarketBarSeries, Ohlc, Ohlcv, Price, Volume},
    timeframe::{CalendarUnit, Timeframe},
};

const DEMO_OHLC_PRICES: [(&str, &str, &str, &str); 9] = [
    ("40.0", "44.0", "38.0", "42.0"),
    ("42.0", "48.0", "41.0", "46.0"),
    ("46.0", "47.0", "41.0", "44.0"),
    ("44.0", "55.0", "42.0", "53.0"),
    ("53.0", "56.0", "47.0", "49.0"),
    ("49.0", "63.0", "48.0", "61.0"),
    ("61.0", "64.0", "54.0", "57.0"),
    ("57.0", "70.0", "56.0", "68.0"),
    ("68.0", "69.0", "61.0", "64.0"),
];

/// Builds a stable sample series without implying that it came from a provider.
pub(crate) fn build_demo_market_series() -> Result<MarketBarSeries> {
    let instrument_id = InstrumentId::new("instrument:DEMO-USD")?;
    let timeframe = Timeframe::calendar(1, CalendarUnit::Day)?;

    let bars = DEMO_OHLC_PRICES
        .iter()
        .enumerate()
        .map(|(index, (open, high, low, close))| {
            let day = u8::try_from(index + 1)?;
            let date = TradingDate::new(2025, 1, day)?;
            let open = open.parse::<Price>()?;
            let high = high.parse::<Price>()?;
            let low = low.parse::<Price>()?;
            let close = close.parse::<Price>()?;
            let ohlc = Ohlc::new(open, high, low, close)?;
            let volume = Volume::from_scaled(1_000 + (index as i128 * 125), 0)?;
            Ok(MarketBar::new(
                BarTime::TradingDate(date),
                Ohlcv::new(ohlc, volume),
            ))
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(MarketBarSeries::from_bars(instrument_id, timeframe, bars)?)
}

#[cfg(test)]
mod tests {
    use candela_chart::time::{CalendarDate, TimePoint};

    use crate::chart::market_series::project_market_bar_series;

    use super::*;

    #[test]
    fn demo_market_series_is_deterministic_and_keeps_domain_metadata() {
        let first = build_demo_market_series().unwrap();
        let second = build_demo_market_series().unwrap();

        assert_eq!(first, second);
        assert_eq!(first.instrument_id().as_str(), "instrument:DEMO-USD");
        assert_eq!(first.timeframe().as_calendar().unwrap().count(), 1);
        assert_eq!(first.bars().len(), DEMO_OHLC_PRICES.len());
        assert_eq!(
            first.bars()[0].time(),
            BarTime::TradingDate(TradingDate::new(2025, 1, 1).unwrap())
        );
        assert_eq!(first.bars()[0].values().ohlc().open().to_string(), "40.0");
        assert_eq!(first.bars()[0].values().ohlc().high().to_string(), "44.0");
        assert_eq!(first.bars()[0].values().ohlc().low().to_string(), "38.0");
        assert_eq!(first.bars()[0].values().ohlc().close().to_string(), "42.0");
        assert_eq!(first.bars()[0].values().volume().to_string(), "1000");
    }

    #[test]
    fn demo_series_projects_into_calendar_chart_candles() {
        let source = build_demo_market_series().unwrap();
        let projected = project_market_bar_series(&source).unwrap();

        assert_eq!(projected.ohlc_observations().len(), DEMO_OHLC_PRICES.len());
        assert_eq!(
            projected.ohlc_observations().observations()[0].time(),
            TimePoint::CalendarDate(CalendarDate::new(2025, 1, 1).unwrap())
        );
        let first = projected.ohlc_observations().observations()[0]
            .value_ref()
            .unwrap();
        assert_eq!(first.open(), 40.0);
        assert_eq!(first.high(), 44.0);
        assert_eq!(first.low(), 38.0);
        assert_eq!(first.close(), 42.0);

        let last = projected.ohlc_observations().observations()[8]
            .value_ref()
            .unwrap();
        assert_eq!(last.open(), 68.0);
        assert_eq!(last.high(), 69.0);
        assert_eq!(last.low(), 61.0);
        assert_eq!(last.close(), 64.0);
        assert_eq!(projected.shared_time_domain().len(), DEMO_OHLC_PRICES.len());
        assert_eq!(
            projected.index_map().observation_count(),
            DEMO_OHLC_PRICES.len()
        );
    }
}
