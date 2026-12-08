use std::collections::BTreeMap;

use thiserror::Error;

use crate::instrument::InstrumentId;

use super::{
    MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId, MarketTradeSeries,
    MarketTradeSeriesError, TradeRevision, TradeSequence, TradeSourceIdentity,
};

/// Authoritative in-memory lifecycle state for the trades of one instrument.
///
/// The active ordered series and identity/source indexes are committed together
/// after each event has passed all validation. Access to an instance is synchronous;
/// callers must serialize mutation when sharing it between tasks or threads.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketTradeLedger {
    instrument_id: InstrumentId,
    records: BTreeMap<MarketTradeId, TradeRecord>,
    source_index: BTreeMap<TradeSourceIdentity, MarketTradeId>,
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
    /// construction error leaves the ledger, source index, and active series unchanged.
    pub fn apply(
        &mut self,
        event: MarketTradeEvent,
    ) -> Result<MarketTradeLedgerUpdate, MarketTradeLedgerError> {
        let trade_id = event.trade_id().clone();
        let revision = event.revision();
        let existing = self.records.get(&trade_id);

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

        if let (Some(previous), Some(incoming)) = (previous_source, event_source) {
            if previous != incoming {
                return Err(MarketTradeLedgerError::SourceIdentityConflict);
            }
        }

        if let Some(source) = event_source {
            if self
                .source_index
                .get(source)
                .is_some_and(|mapped_id| mapped_id != &trade_id)
            {
                return Err(MarketTradeLedgerError::SourceIdentityInUse);
            }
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

        let mut next_records = self.records.clone();
        let mut next_source_index = self.source_index.clone();
        if let Some(source) = &source_identity {
            next_source_index.insert(source.clone(), trade_id.clone());
        }
        next_records.insert(
            trade_id,
            TradeRecord {
                revision,
                latest_event: event,
                source_identity,
                active_trade,
            },
        );

        let next_series = build_active_series(&self.instrument_id, &next_records)?;
        self.records = next_records;
        self.source_index = next_source_index;
        self.series = next_series;

        Ok(MarketTradeLedgerUpdate {
            disposition: MarketTradeLedgerDisposition::Applied,
            previous_trade,
            current_trade: active_trade,
        })
    }
}

fn build_active_series(
    instrument_id: &InstrumentId,
    records: &BTreeMap<MarketTradeId, TradeRecord>,
) -> Result<MarketTradeSeries, MarketTradeLedgerError> {
    let mut ordered =
        BTreeMap::<(MarketTimestamp, TradeSequence), (MarketTradeId, MarketTrade)>::new();
    for (trade_id, record) in records {
        if let Some(trade) = record.active_trade {
            let key = (trade.timestamp(), trade.sequence());
            if let Some((existing_id, _)) = ordered.get(&key) {
                return Err(MarketTradeLedgerError::DuplicateOrderKey {
                    existing: existing_id.clone(),
                    incoming: trade_id.clone(),
                });
            }
            ordered.insert(key, (trade_id.clone(), trade));
        }
    }

    let trades = ordered.into_values().map(|(_, trade)| trade).collect();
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
