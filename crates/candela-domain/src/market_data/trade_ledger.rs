use std::collections::BTreeMap;

use thiserror::Error;

use crate::instrument::InstrumentId;

use super::{
    MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId, MarketTradeSeries,
    MarketTradeSeriesError, TradeRevision, TradeSequence, TradeSourceIdentity,
};

type TradeRecords = BTreeMap<MarketTradeId, TradeRecord>;
type SourceIndex = BTreeMap<TradeSourceIdentity, MarketTradeId>;
type OrderIndex = BTreeMap<(MarketTimestamp, TradeSequence), (MarketTradeId, MarketTrade)>;

/// Authoritative in-memory lifecycle state for the trades of one instrument.
///
/// The active ordered series and identity/source indexes are committed together
/// after each event has passed all validation. Access to an instance is synchronous;
/// callers must serialize mutation when sharing it between tasks or threads.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketTradeLedger {
    instrument_id: InstrumentId,
    records: TradeRecords,
    source_index: SourceIndex,
    order_index: OrderIndex,
    series: MarketTradeSeries,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TradeRecord {
    revision: TradeRevision,
    latest_event: MarketTradeEvent,
    source_identity: Option<TradeSourceIdentity>,
    active_trade: Option<MarketTrade>,
}

impl MarketTradeLedger {
    /// Creates an empty lifecycle ledger for one instrument.
    pub fn new(instrument_id: InstrumentId) -> Self {
        Self {
            series: MarketTradeSeries::new(instrument_id.clone()),
            instrument_id,
            records: BTreeMap::new(),
            source_index: BTreeMap::new(),
            order_index: BTreeMap::new(),
        }
    }

    /// Returns the instrument identity owned by this ledger.
    pub fn instrument_id(&self) -> &InstrumentId {
        &self.instrument_id
    }

    /// Returns the active trades in strict timestamp/sequence order.
    pub fn series(&self) -> &MarketTradeSeries {
        &self.series
    }

    /// Returns the number of canonical identities, including cancelled tombstones.
    pub fn identity_count(&self) -> usize {
        self.records.len()
    }

    /// Returns the number of currently active executions.
    pub fn active_count(&self) -> usize {
        self.series.len()
    }

    /// Returns the latest accepted revision for a canonical identity.
    pub fn revision(&self, trade_id: &MarketTradeId) -> Option<TradeRevision> {
        self.records.get(trade_id).map(|record| record.revision)
    }

    /// Returns the active observation for an identity, or `None` if unknown/cancelled.
    pub fn active_trade(&self, trade_id: &MarketTradeId) -> Option<MarketTrade> {
        self.records
            .get(trade_id)
            .and_then(|record| record.active_trade)
    }

    /// Returns the canonical identity associated with a provider-scoped source identity.
    pub fn resolve_source(&self, source: &TradeSourceIdentity) -> Option<&MarketTradeId> {
        self.source_index.get(source)
    }

    /// Applies one lifecycle event atomically.
    ///
    /// Exact replay of the latest event is idempotent. Any validation or series
    /// construction error leaves the ledger, indexes, and active series unchanged.
    pub fn apply(
        &mut self,
        event: MarketTradeEvent,
    ) -> Result<MarketTradeLedgerUpdate, MarketTradeLedgerError> {
        let mut records = self.records.clone();
        let mut source_index = self.source_index.clone();
        let mut order_index = self.order_index.clone();
        let update = apply_event(&mut records, &mut source_index, &mut order_index, event)?;

        if update.disposition() == MarketTradeLedgerDisposition::Duplicate {
            return Ok(update);
        }

        let series = build_active_series(&self.instrument_id, &order_index)?;
        self.records = records;
        self.source_index = source_index;
        self.order_index = order_index;
        self.series = series;

        Ok(update)
    }

    /// Replays a sequence of lifecycle events as one atomic ledger transaction.
    ///
    /// Every event is validated in order, including intermediate order-key conflicts.
    /// The active ordered series is materialized once after the final event, avoiding
    /// repeated full-series rebuilds during startup recovery and bulk imports. On error,
    /// the original ledger remains unchanged and the error identifies the zero-based
    /// event index that failed.
    pub fn replay<I>(&mut self, events: I) -> Result<(), MarketTradeLedgerReplayError>
    where
        I: IntoIterator<Item = MarketTradeEvent>,
    {
        let mut records = self.records.clone();
        let mut source_index = self.source_index.clone();
        let mut order_index = self.order_index.clone();
        let mut event_count = 0;

        for (event_index, event) in events.into_iter().enumerate() {
            event_count = event_index + 1;
            apply_event(&mut records, &mut source_index, &mut order_index, event).map_err(
                |source| MarketTradeLedgerReplayError {
                    event_index,
                    source,
                },
            )?;
        }

        let series = build_active_series(&self.instrument_id, &order_index).map_err(|source| {
            MarketTradeLedgerReplayError {
                event_index: event_count,
                source,
            }
        })?;
        self.records = records;
        self.source_index = source_index;
        self.order_index = order_index;
        self.series = series;
        Ok(())
    }
}

fn apply_event(
    records: &mut TradeRecords,
    source_index: &mut SourceIndex,
    order_index: &mut OrderIndex,
    event: MarketTradeEvent,
) -> Result<MarketTradeLedgerUpdate, MarketTradeLedgerError> {
    let trade_id = event.trade_id().clone();
    let revision = event.revision();
    let existing = records.get(&trade_id);

    if let Some(record) = existing {
        if revision < record.revision {
            return Err(MarketTradeLedgerError::StaleRevision {
                current: record.revision,
                incoming: revision,
            });
        }
        if revision == record.revision {
            if event == record.latest_event {
                return Ok(MarketTradeLedgerUpdate {
                    disposition: MarketTradeLedgerDisposition::Duplicate,
                    previous_trade: record.active_trade,
                    current_trade: record.active_trade,
                });
            }
            return Err(MarketTradeLedgerError::RevisionConflict { revision });
        }
    }

    let previous_trade = existing.and_then(|record| record.active_trade);
    let previous_source = existing.and_then(|record| record.source_identity.as_ref());
    let event_source = event.source_identity();

    if let (Some(previous), Some(incoming)) = (previous_source, event_source)
        && previous != incoming
    {
        return Err(MarketTradeLedgerError::SourceIdentityConflict);
    }

    if let Some(source) = event_source
        && source_index
            .get(source)
            .is_some_and(|mapped_id| mapped_id != &trade_id)
    {
        return Err(MarketTradeLedgerError::SourceIdentityInUse);
    }

    let (active_trade, source_identity) = match (&event, existing) {
        (MarketTradeEvent::New { trade, .. }, None) => {
            if revision.value() != 1 {
                return Err(MarketTradeLedgerError::InvalidInitialRevision { revision });
            }
            (Some(*trade), event_source.cloned())
        }
        (MarketTradeEvent::New { .. }, Some(_)) => {
            return Err(MarketTradeLedgerError::LifecycleConflict);
        }
        (MarketTradeEvent::Corrected { trade, .. }, Some(record)) => {
            if record.active_trade.is_none() {
                return Err(MarketTradeLedgerError::CancelledTrade);
            }
            (
                Some(*trade),
                record
                    .source_identity
                    .clone()
                    .or_else(|| event_source.cloned()),
            )
        }
        (MarketTradeEvent::Cancelled { .. }, Some(record)) => (
            None,
            record
                .source_identity
                .clone()
                .or_else(|| event_source.cloned()),
        ),
        (MarketTradeEvent::Corrected { .. } | MarketTradeEvent::Cancelled { .. }, None) => {
            return Err(MarketTradeLedgerError::UnknownTrade);
        }
    };

    if let Some(previous) = previous_trade {
        order_index.remove(&(previous.timestamp(), previous.sequence()));
    }
    if let Some(trade) = active_trade {
        let key = (trade.timestamp(), trade.sequence());
        if let Some((existing_id, _)) = order_index.get(&key) {
            return Err(MarketTradeLedgerError::DuplicateOrderKey {
                existing: existing_id.clone(),
                incoming: trade_id,
            });
        }
        order_index.insert(key, (trade_id.clone(), trade));
    }
    if let Some(source) = &source_identity {
        source_index.insert(source.clone(), trade_id.clone());
    }

    records.insert(
        trade_id,
        TradeRecord {
            revision,
            latest_event: event,
            source_identity,
            active_trade,
        },
    );

    Ok(MarketTradeLedgerUpdate {
        disposition: MarketTradeLedgerDisposition::Applied,
        previous_trade,
        current_trade: active_trade,
    })
}

fn build_active_series(
    instrument_id: &InstrumentId,
    order_index: &OrderIndex,
) -> Result<MarketTradeSeries, MarketTradeLedgerError> {
    let trades = order_index.values().map(|(_, trade)| *trade).collect();
    MarketTradeSeries::from_trades(instrument_id.clone(), trades).map_err(Into::into)
}

/// Outcome of applying a lifecycle event to a trade ledger.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MarketTradeLedgerUpdate {
    disposition: MarketTradeLedgerDisposition,
    previous_trade: Option<MarketTrade>,
    current_trade: Option<MarketTrade>,
}

impl MarketTradeLedgerUpdate {
    /// Returns whether this operation changed ledger state or replayed an exact duplicate.
    pub const fn disposition(self) -> MarketTradeLedgerDisposition {
        self.disposition
    }

    /// Returns the active observation before this event, if any.
    pub const fn previous_trade(self) -> Option<MarketTrade> {
        self.previous_trade
    }

    /// Returns the active observation after this event, if any.
    pub const fn current_trade(self) -> Option<MarketTrade> {
        self.current_trade
    }
}

/// Error returned when a bulk trade-ledger replay cannot be completed.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("trade ledger replay failed at event index {event_index}: {source}")]
pub struct MarketTradeLedgerReplayError {
    event_index: usize,
    #[source]
    source: MarketTradeLedgerError,
}

impl MarketTradeLedgerReplayError {
    /// Returns the zero-based index of the event that failed, or the event count
    /// when final series materialization failed after all events were applied.
    pub const fn event_index(&self) -> usize {
        self.event_index
    }

    /// Returns the underlying lifecycle or series validation error.
    pub const fn source(&self) -> &MarketTradeLedgerError {
        &self.source
    }

    /// Consumes the replay error and returns its underlying domain error.
    pub fn into_source(self) -> MarketTradeLedgerError {
        self.source
    }
}

/// Whether a lifecycle event was newly applied or was an exact replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarketTradeLedgerDisposition {
    /// The event was validated and committed.
    Applied,
    /// The exact latest event was replayed and no state changed.
    Duplicate,
}

/// Error returned when a lifecycle event cannot be applied to a trade ledger.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum MarketTradeLedgerError {
    /// A correction or cancellation references an unknown canonical identity.
    #[error("market trade identity does not exist")]
    UnknownTrade,
    /// The first event for a canonical identity must be revision one.
    #[error("initial trade revision must be one, received {revision:?}")]
    InvalidInitialRevision {
        /// Revision supplied by the first event for this identity.
        revision: TradeRevision,
    },
    /// The incoming revision is older than the latest accepted revision.
    #[error("trade revision {incoming:?} is older than current revision {current:?}")]
    StaleRevision {
        /// Latest accepted revision.
        current: TradeRevision,
        /// Incoming stale revision.
        incoming: TradeRevision,
    },
    /// The current revision was reused with different event content.
    #[error("trade revision {revision:?} was reused with different event content")]
    RevisionConflict {
        /// Revision whose content conflicts with the accepted event.
        revision: TradeRevision,
    },
    /// A new event attempted to establish an already known identity.
    #[error("new event conflicts with an existing trade lifecycle")]
    LifecycleConflict,
    /// A correction attempted to reactivate a cancelled identity.
    #[error("a cancelled trade identity cannot be reactivated")]
    CancelledTrade,
    /// An event attempted to replace a canonical identity's established source identity.
    #[error("trade source identity cannot change after it has been established")]
    SourceIdentityConflict,
    /// A source identity is already mapped to another canonical identity.
    #[error("trade source identity is already assigned to another canonical trade")]
    SourceIdentityInUse,
    /// Two active canonical identities have the same timestamp/sequence order key.
    #[error("trade order key conflicts between {existing} and {incoming}")]
    DuplicateOrderKey {
        /// Existing canonical identity owning the order key.
        existing: MarketTradeId,
        /// Incoming canonical identity attempting to use the order key.
        incoming: MarketTradeId,
    },
    /// The derived active series violated its ordering contract.
    #[error(transparent)]
    Series(#[from] MarketTradeSeriesError),
}
