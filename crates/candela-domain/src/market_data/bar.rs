use super::{BarTime, Ohlcv};

/// One timestamped or date-keyed OHLCV market bar. Its coordinate identifies the intraday bar start or date label.
///
/// Instrument identity and timeframe belong to the containing series, not to
/// each individual bar. This value does not perform aggregation or ordering.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MarketBar {
    time: BarTime,
    values: Ohlcv,
}

impl MarketBar {
    /// Combines a validated time coordinate with validated OHLCV values.
    pub const fn new(time: BarTime, values: Ohlcv) -> Self {
        Self { time, values }
    }

    /// Returns the bar start timestamp or its trading-date label.
    pub const fn time(self) -> BarTime {
        self.time
    }

    /// Returns the exact decimal OHLCV values.
    pub const fn values(self) -> Ohlcv {
        self.values
    }
}

#[cfg(test)]
mod tests {
    use crate::market_calendar::TradingDate;

    use super::*;
    use crate::market_data::{MarketTimestamp, Ohlc, Price, Volume};

    #[test]
    fn composes_utc_timestamp_and_ohlcv_values() {
        let time = BarTime::UtcTimestamp(
            MarketTimestamp::from_unix_nanoseconds(1_735_689_600_123_456_789).unwrap(),
        );
        let prices = Ohlc::new(
            "100.01".parse::<Price>().unwrap(),
            "102.50".parse().unwrap(),
            "99.95".parse().unwrap(),
            "101.25".parse().unwrap(),
        )
        .unwrap();
        let values = Ohlcv::new(prices, "1234.5678".parse::<Volume>().unwrap());
        let bar = MarketBar::new(time, values);

        assert_eq!(bar.time(), time);
        assert_eq!(bar.values().ohlc().close().to_string(), "101.25");
        assert_eq!(bar.values().volume().to_string(), "1234.5678");
    }

    #[test]
    fn composes_date_keyed_ohlcv_values_without_midnight_conversion() {
        let time = BarTime::TradingDate(TradingDate::new(2024, 2, 29).unwrap());
        let prices = Ohlc::new(
            "10".parse::<Price>().unwrap(),
            "12".parse().unwrap(),
            "9".parse().unwrap(),
            "11".parse().unwrap(),
        )
        .unwrap();
        let bar = MarketBar::new(time, Ohlcv::new(prices, Volume::zero()));

        assert_eq!(bar.time(), time);
        assert_eq!(
            bar.time().domain(),
            crate::market_data::BarTimeDomain::TradingDate
        );
    }
}
