use std::cmp::Ordering;

use crate::instrument::InstrumentId;

use super::{
    MarketTrade,
    ordered::{self, OrderedCollectionError, OrderedUpdateOutcome},
};

/// Ordered raw trade observations for one instrument.
///
/// Trades are ordered by UTC timestamp and then by their stable sequence. The
/// sequence disambiguates executions that share the same timestamp.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketTradeSeries {
    instrument_id: InstrumentId,
    trades: Vec<MarketTrade>,
}

impl MarketTradeSeries {
    /// Creates an empty trade series for one instrument.
    pub fn new(instrument_id: InstrumentId) -> Self {
        Self {
            instrument_id,
            trades: Vec::new(),
        }
    }

    /// Creates a trade series after validating strict timestamp/sequence ordering.
    pub fn from_trades(
        instrument_id: InstrumentId,
        trades: Vec<MarketTrade>,
    ) -> Result<Self, MarketTradeSeriesError> {
        let mut series = Self::new(instrument_id);
        series.replace_all(trades)?;
        Ok(series)
    }

    /// Returns the stable instrument identity for this series.
    pub fn instrument_id(&self) -> &InstrumentId {
        &self.instrument_id
    }

    /// Returns all trades in strict timestamp/sequence order.
    pub fn trades(&self) -> &[MarketTrade] {
        &self.trades
    }

    /// Returns the number of trades in this series.
    pub fn len(&self) -> usize {
        self.trades.len()
    }

    /// Returns whether this series contains no trades.
    pub fn is_empty(&self) -> bool {
        self.trades.is_empty()
    }

    /// Returns the latest trade in timestamp/sequence order, if present.
    pub fn latest(&self) -> Option<MarketTrade> {
        self.trades.last().copied()
    }

    /// Replaces the complete dataset after validating it transactionally.
    pub fn replace_all(&mut self, trades: Vec<MarketTrade>) -> Result<(), MarketTradeSeriesError> {
        ordered::replace_all(&mut self.trades, trades, compare_trades).map_err(map_ordered_error)
    }

    /// Appends a newer trade or replaces the latest trade with the same order key.
    /// Older order keys must use [`Self::update_historical`].
    pub fn update_latest(
        &mut self,
        trade: MarketTrade,
    ) -> Result<MarketTradeUpdateOutcome, MarketTradeSeriesError> {
        ordered::update_latest(&mut self.trades, trade, compare_trades)
            .map(map_update_outcome)
            .map_err(map_ordered_error)
    }

    /// Inserts or replaces a trade at any timestamp/sequence key while preserving order.
    /// Historical insertion is O(n) because it shifts the contiguous backing vector.
    pub fn update_historical(
        &mut self,
        trade: MarketTrade,
    ) -> Result<MarketTradeUpdateOutcome, MarketTradeSeriesError> {
        ordered::update_historical(&mut self.trades, trade, compare_trades)
            .map(map_update_outcome)
            .map_err(map_ordered_error)
    }

    /// Removes all trades while preserving the series instrument identity.
    pub fn clear(&mut self) {
        self.trades.clear();
    }
}

fn compare_trades(left: &MarketTrade, right: &MarketTrade) -> Option<Ordering> {
    Some(
        left.timestamp()
            .cmp(&right.timestamp())
            .then_with(|| left.sequence().cmp(&right.sequence())),
    )
}

fn map_update_outcome(outcome: OrderedUpdateOutcome) -> MarketTradeUpdateOutcome {
    match outcome {
        OrderedUpdateOutcome::Appended => MarketTradeUpdateOutcome::Appended,
        OrderedUpdateOutcome::ReplacedLatest => MarketTradeUpdateOutcome::ReplacedLatest,
        OrderedUpdateOutcome::InsertedHistorical => MarketTradeUpdateOutcome::InsertedHistorical,
        OrderedUpdateOutcome::ReplacedHistorical => MarketTradeUpdateOutcome::ReplacedHistorical,
    }
}

fn map_ordered_error(error: OrderedCollectionError) -> MarketTradeSeriesError {
    match error {
        OrderedCollectionError::OutOfOrder => MarketTradeSeriesError::OutOfOrder,
        OrderedCollectionError::NonIncreasingOrder => MarketTradeSeriesError::NonIncreasingOrder,
    }
}

/// Result of applying a trade update to a market trade series.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarketTradeUpdateOutcome {
    /// A new latest trade was appended.
    Appended,
    /// The latest trade was replaced at the same timestamp/sequence key.
    ReplacedLatest,
    /// A new historical trade was inserted.
    InsertedHistorical,
    /// An existing historical trade was replaced.
    ReplacedHistorical,
}

/// Error returned when a market-trade series ordering invariant would be violated.
#[derive(Clone, Copy, Debug, Eq, thiserror::Error, PartialEq)]
pub enum MarketTradeSeriesError {
    /// A latest update is older than the current latest timestamp/sequence key.
    #[error("trade order key is older than the latest series key")]
    OutOfOrder,
    /// A replacement dataset must have strictly increasing unique timestamp/sequence keys.
    #[error("market trades must have strictly increasing unique timestamp/sequence keys")]
    NonIncreasingOrder,
}

#[cfg(test)]
#[path = "trade_series_tests.rs"]
mod tests;
