use thiserror::Error;

use crate::{instrument::InstrumentId, market_calendar::MarketCalendar, timeframe::Timeframe};

use super::{
    MarketBarSeries, MarketTradeAggregationError, MarketTradeAggregator, MarketTradeEvent,
    MarketTradeLedger, MarketTradeLedgerDisposition, MarketTradeLedgerError,
    MarketTradeLedgerReplayError, MarketTradeLedgerUpdate, OutOfSessionTradePolicy,
};

/// Atomically maintained OHLCV materialization of a revisioned trade ledger.
///
/// Each accepted lifecycle event is staged against a cloned ledger and fully
/// re-aggregated before either published view is replaced. The calendar and
/// aggregation policy are fixed for the lifetime of the projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketTradeProjection {
    ledger: MarketTradeLedger,
    calendar: MarketCalendar,
    timeframe: Timeframe,
    out_of_session: OutOfSessionTradePolicy,
    bars: MarketBarSeries,
}

impl MarketTradeProjection {
    /// Creates an empty projection for one instrument and aggregation contract.
    pub fn new(
        instrument_id: InstrumentId,
        calendar: MarketCalendar,
        timeframe: Timeframe,
        out_of_session: OutOfSessionTradePolicy,
    ) -> Self {
        Self {
            ledger: MarketTradeLedger::new(instrument_id.clone()),
            calendar,
            timeframe,
            out_of_session,
            bars: MarketBarSeries::new(instrument_id, timeframe),
        }
    }

    /// Returns the authoritative lifecycle ledger through a read-only view.
    pub const fn ledger(&self) -> &MarketTradeLedger {
        &self.ledger
    }

    /// Returns the current OHLCV materialization.
    pub const fn bars(&self) -> &MarketBarSeries {
        &self.bars
    }

    /// Returns the fixed timeframe used by this projection.
    pub const fn timeframe(&self) -> Timeframe {
        self.timeframe
    }

    /// Applies a lifecycle event and atomically publishes ledger and bars.
    ///
    /// The full active trade series is re-aggregated for every newly accepted
    /// event. Exact duplicate replays do not rebuild or replace either view.
    pub fn apply(
        &mut self,
        event: MarketTradeEvent,
    ) -> Result<MarketTradeProjectionUpdate, MarketTradeProjectionError> {
        let mut next_ledger = self.ledger.clone();
        let ledger_update = next_ledger.apply(event)?;

        if ledger_update.disposition() == MarketTradeLedgerDisposition::Duplicate {
            return Ok(MarketTradeProjectionUpdate { ledger_update });
        }

        let next_bars = MarketTradeAggregator::new(&self.calendar).aggregate_with_policy(
            next_ledger.series(),
            self.timeframe,
            self.out_of_session,
        )?;

        self.ledger = next_ledger;
        self.bars = next_bars;

        Ok(MarketTradeProjectionUpdate { ledger_update })
    }

    /// Replays lifecycle events as one atomic ledger and OHLCV transaction.
    ///
    /// Ledger lifecycle and order-key rules are validated for every event in order.
    /// The active series and OHLCV bars are materialized once for the final state under
    /// the current calendar/timeframe/policy; intermediate historical bars are not
    /// revalidated. Neither published view changes if replay or final aggregation fails.
    pub fn replay<I>(&mut self, events: I) -> Result<(), MarketTradeProjectionReplayError>
    where
        I: IntoIterator<Item = MarketTradeEvent>,
    {
        let mut next_ledger = self.ledger.clone();
        next_ledger.replay(events)?;
        let next_bars = MarketTradeAggregator::new(&self.calendar).aggregate_with_policy(
            next_ledger.series(),
            self.timeframe,
            self.out_of_session,
        )?;

        self.ledger = next_ledger;
        self.bars = next_bars;
        Ok(())
    }
}

/// Result of a successfully applied projection lifecycle event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MarketTradeProjectionUpdate {
    ledger_update: MarketTradeLedgerUpdate,
}

impl MarketTradeProjectionUpdate {
    /// Returns the lifecycle change, including the previous and current trade.
    pub const fn ledger_update(self) -> MarketTradeLedgerUpdate {
        self.ledger_update
    }

    /// Returns whether this call changed the published state.
    pub const fn changed(self) -> bool {
        matches!(
            self.ledger_update.disposition(),
            MarketTradeLedgerDisposition::Applied
        )
    }
}

/// Error returned when bulk lifecycle replay cannot be committed with its OHLCV view.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum MarketTradeProjectionReplayError {
    /// A lifecycle event failed ledger validation during replay.
    #[error(transparent)]
    Ledger(#[from] MarketTradeLedgerReplayError),
    /// The final active trade series could not be aggregated into OHLCV bars.
    #[error(transparent)]
    Aggregation(#[from] MarketTradeAggregationError),
}

/// Error returned when a lifecycle event cannot be committed with its OHLCV view.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum MarketTradeProjectionError {
    /// Lifecycle validation or staged ledger construction failed.
    #[error(transparent)]
    Ledger(#[from] MarketTradeLedgerError),
    /// The staged active trades could not be represented by the configured bars.
    #[error(transparent)]
    Aggregation(#[from] MarketTradeAggregationError),
}
