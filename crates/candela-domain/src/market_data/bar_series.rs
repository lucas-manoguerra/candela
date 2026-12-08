use std::cmp::Ordering;

use crate::{instrument::InstrumentId, timeframe::Timeframe};

use super::{BarTime, BarTimeDomain, MarketBar};

/// Ordered market bars for one instrument and one timeframe.
///
/// Fixed timeframes require UTC timestamps; calendar timeframes require local
/// trading-date coordinates. Bars are stored in strictly increasing time order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketBarSeries {
    instrument_id: InstrumentId,
    timeframe: Timeframe,
    bars: Vec<MarketBar>,
}

impl MarketBarSeries {
    /// Creates an empty series and derives its time domain from the timeframe.
    pub fn new(instrument_id: InstrumentId, timeframe: Timeframe) -> Self {
        Self {
            instrument_id,
            timeframe,
            bars: Vec::new(),
        }
    }

    /// Creates a series from bars after validating domain and strict time ordering.
    pub fn from_bars(
        instrument_id: InstrumentId,
        timeframe: Timeframe,
        bars: Vec<MarketBar>,
    ) -> Result<Self, MarketBarSeriesError> {
        let mut series = Self::new(instrument_id, timeframe);
        series.replace_all(bars)?;
        Ok(series)
    }

    /// Returns the stable instrument identity for this series.
    pub fn instrument_id(&self) -> &InstrumentId {
        &self.instrument_id
    }

    /// Returns the time-based aggregation interval for this series.
    pub const fn timeframe(&self) -> Timeframe {
        self.timeframe
    }

    /// Returns the required horizontal coordinate domain.
    pub const fn time_domain(&self) -> BarTimeDomain {
        match self.timeframe {
            Timeframe::Fixed(_) => BarTimeDomain::UtcTimestamp,
            Timeframe::Calendar(_) => BarTimeDomain::TradingDate,
        }
    }

    /// Returns all bars in strictly increasing time order.
    pub fn bars(&self) -> &[MarketBar] {
        &self.bars
    }

    /// Returns the number of bars in this series.
    pub fn len(&self) -> usize {
        self.bars.len()
    }

    /// Returns whether this series contains no bars.
    pub fn is_empty(&self) -> bool {
        self.bars.is_empty()
    }

    /// Returns the latest bar, if present.
    pub fn latest(&self) -> Option<MarketBar> {
        self.bars.last().copied()
    }

    /// Replaces the complete dataset after validating it transactionally.
    pub fn replace_all(&mut self, bars: Vec<MarketBar>) -> Result<(), MarketBarSeriesError> {
        let mut previous: Option<BarTime> = None;
        for bar in &bars {
            self.validate_domain(bar)?;
            if let Some(previous_time) = previous {
                if !matches!(
                    previous_time.cmp_same_domain(bar.time()),
                    Some(Ordering::Less)
                ) {
                    return Err(MarketBarSeriesError::NonIncreasingTime);
                }
            }
            previous = Some(bar.time());
        }
        self.bars = bars;
        Ok(())
    }

    /// Appends a newer bar or replaces the latest bar at the same time coordinate.
    /// Older coordinates must use [`Self::update_historical`].
    pub fn update_latest(
        &mut self,
        bar: MarketBar,
    ) -> Result<MarketBarUpdateOutcome, MarketBarSeriesError> {
        self.validate_domain(&bar)?;
        let Some(latest) = self.bars.last() else {
            self.bars.push(bar);
            return Ok(MarketBarUpdateOutcome::Appended);
        };

        match bar
            .time()
            .cmp_same_domain(latest.time())
            .ok_or(MarketBarSeriesError::NonIncreasingTime)?
        {
            Ordering::Greater => {
                self.bars.push(bar);
                Ok(MarketBarUpdateOutcome::Appended)
            }
            Ordering::Equal => {
                let latest_index = self.bars.len() - 1;
                self.bars[latest_index] = bar;
                Ok(MarketBarUpdateOutcome::ReplacedLatest)
            }
            Ordering::Less => Err(MarketBarSeriesError::OutOfOrder),
        }
    }

    /// Inserts or replaces a bar at any time while preserving strict ordering.
    /// Historical insertion is O(n) because it shifts the contiguous backing vector.
    pub fn update_historical(
        &mut self,
        bar: MarketBar,
    ) -> Result<MarketBarUpdateOutcome, MarketBarSeriesError> {
        self.validate_domain(&bar)?;
        let target = bar.time();
        if let Some(latest) = self.bars.last() {
            match target
                .cmp_same_domain(latest.time())
                .ok_or(MarketBarSeriesError::NonIncreasingTime)?
            {
                Ordering::Greater => {
                    self.bars.push(bar);
                    return Ok(MarketBarUpdateOutcome::Appended);
                }
                Ordering::Equal => {
                    let latest_index = self.bars.len() - 1;
                    self.bars[latest_index] = bar;
                    return Ok(MarketBarUpdateOutcome::ReplacedLatest);
                }
                Ordering::Less => {}
            }
        } else {
            self.bars.push(bar);
            return Ok(MarketBarUpdateOutcome::Appended);
        }
        let mut low = 0;
        let mut high = self.bars.len();

        while low < high {
            let middle = low + (high - low) / 2;
            let ordering = self.bars[middle]
                .time()
                .cmp_same_domain(target)
                .ok_or(MarketBarSeriesError::NonIncreasingTime)?;

            match ordering {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => {
                    self.bars[middle] = bar;
                    return if middle + 1 == self.bars.len() {
                        Ok(MarketBarUpdateOutcome::ReplacedLatest)
                    } else {
                        Ok(MarketBarUpdateOutcome::ReplacedHistorical)
                    };
                }
            }
        }

        self.bars.insert(low, bar);
        Ok(MarketBarUpdateOutcome::InsertedHistorical)
    }

    /// Removes all bars while preserving the series instrument and timeframe.
    pub fn clear(&mut self) {
        self.bars.clear();
    }

    fn validate_domain(&self, bar: &MarketBar) -> Result<(), MarketBarSeriesError> {
        let actual = bar.time().domain();
        let expected = self.time_domain();
        if actual != expected {
            return Err(MarketBarSeriesError::WrongTimeDomain { expected, actual });
        }
        Ok(())
    }
}

/// Result of applying a bar update to a market series.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarketBarUpdateOutcome {
    /// A new latest bar was appended.
    Appended,
    /// The latest bar was replaced at the same time coordinate.
    ReplacedLatest,
    /// A new bar was inserted before the latest coordinate.
    InsertedHistorical,
    /// An existing non-latest bar was replaced.
    ReplacedHistorical,
}

/// Error returned when a market-bar series invariant would be violated.
#[derive(Clone, Copy, Debug, Eq, thiserror::Error, PartialEq)]
pub enum MarketBarSeriesError {
    /// The bar coordinate does not match the timeframe's required domain.
    #[error("bar time domain {actual:?} does not match series domain {expected:?}")]
    WrongTimeDomain {
        /// Required coordinate domain.
        expected: BarTimeDomain,
        /// Actual coordinate domain supplied by the bar.
        actual: BarTimeDomain,
    },
    /// A latest update is older than the current latest bar.
    #[error("bar time is older than the latest series coordinate")]
    OutOfOrder,
    /// A replacement dataset must have strictly increasing unique time coordinates.
    #[error("market bars must have strictly increasing unique time coordinates")]
    NonIncreasingTime,
}

#[cfg(test)]
#[path = "bar_series_tests.rs"]
mod tests;
