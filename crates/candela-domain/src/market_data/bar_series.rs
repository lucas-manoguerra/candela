use crate::{instrument::InstrumentId, timeframe::Timeframe};

use super::{
    BarTimeDomain, MarketBar,
    ordered::{self, OrderedCollectionError, OrderedUpdateOutcome},
};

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

    /// Returns the coordinate domain required by this timeframe.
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
        for bar in &bars {
            self.validate_domain(bar)?;
        }
        ordered::replace_all(&mut self.bars, bars, |left, right| {
            left.time().cmp_same_domain(right.time())
        })
        .map_err(map_ordered_error)
    }

    /// Appends a newer bar or replaces the latest bar at the same time coordinate.
    /// Older coordinates must use [`Self::update_historical`].
    pub fn update_latest(
        &mut self,
        bar: MarketBar,
    ) -> Result<MarketBarUpdateOutcome, MarketBarSeriesError> {
        self.validate_domain(&bar)?;
        ordered::update_latest(&mut self.bars, bar, |left, right| {
            left.time().cmp_same_domain(right.time())
        })
        .map(map_update_outcome)
        .map_err(map_ordered_error)
    }

    /// Inserts or replaces a bar at any time while preserving strict ordering.
    /// Historical insertion is O(n) because it shifts the contiguous backing vector.
    pub fn update_historical(
        &mut self,
        bar: MarketBar,
    ) -> Result<MarketBarUpdateOutcome, MarketBarSeriesError> {
        self.validate_domain(&bar)?;
        ordered::update_historical(&mut self.bars, bar, |left, right| {
            left.time().cmp_same_domain(right.time())
        })
        .map(map_update_outcome)
        .map_err(map_ordered_error)
    }

    /// Removes all bars while preserving the series instrument and timeframe.
    pub fn clear(&mut self) {
        self.bars.clear();
    }

    fn validate_domain(&self, bar: &MarketBar) -> Result<(), MarketBarSeriesError> {
        let expected = self.time_domain();
        let actual = bar.time().domain();
        if actual != expected {
            return Err(MarketBarSeriesError::WrongTimeDomain { expected, actual });
        }
        Ok(())
    }
}

fn map_update_outcome(outcome: OrderedUpdateOutcome) -> MarketBarUpdateOutcome {
    match outcome {
        OrderedUpdateOutcome::Appended => MarketBarUpdateOutcome::Appended,
        OrderedUpdateOutcome::ReplacedLatest => MarketBarUpdateOutcome::ReplacedLatest,
        OrderedUpdateOutcome::InsertedHistorical => MarketBarUpdateOutcome::InsertedHistorical,
        OrderedUpdateOutcome::ReplacedHistorical => MarketBarUpdateOutcome::ReplacedHistorical,
    }
}

fn map_ordered_error(error: OrderedCollectionError) -> MarketBarSeriesError {
    match error {
        OrderedCollectionError::OutOfOrder => MarketBarSeriesError::OutOfOrder,
        OrderedCollectionError::NonIncreasingOrder => MarketBarSeriesError::NonIncreasingTime,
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
