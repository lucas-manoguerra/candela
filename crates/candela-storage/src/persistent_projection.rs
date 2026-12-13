use std::path::Path;

use candela_domain::market_data::{
    MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId, MarketTradeProjection,
    MarketTradeProjectionUpdate, Price, TradeRevision, TradeSourceIdentity, Volume,
};

use crate::{
    error::StorageError,
    provider_message::{IngestedTradeDisposition, ProviderMessageKey},
    sqlite_store::{AppendDisposition, SqliteTradeEventStore},
};

/// Validated domain inputs used when the storage coordinator assigns a fallback sequence.
pub struct NewTrade {
    trade_id: MarketTradeId,
    revision: TradeRevision,
    source_identity: Option<TradeSourceIdentity>,
    timestamp: MarketTimestamp,
    price: Price,
    volume: Volume,
}

impl NewTrade {
    /// Creates a new trade request without assigning its ordering sequence.
    pub const fn new(
        trade_id: MarketTradeId,
        revision: TradeRevision,
        source_identity: Option<TradeSourceIdentity>,
        timestamp: MarketTimestamp,
        price: Price,
        volume: Volume,
    ) -> Self {
        Self {
            trade_id,
            revision,
            source_identity,
            timestamp,
            price,
            volume,
        }
    }
}

/// Result of durably applying a provider message to the trade projection.
pub struct IngestedTradeUpdate {
    projection_update: MarketTradeProjectionUpdate,
    disposition: IngestedTradeDisposition,
}

impl IngestedTradeUpdate {
    /// Returns the corresponding domain projection update.
    pub const fn projection_update(&self) -> &MarketTradeProjectionUpdate {
        &self.projection_update
    }

    /// Returns whether this provider message or lifecycle event was already recorded.
    pub const fn disposition(&self) -> IngestedTradeDisposition {
        self.disposition
    }
}

/// SQLite-backed coordinator for a durable trade journal and its OHLCV projection.
///
/// The journal is authoritative. The in-memory ledger and bars are rebuilt from
/// its ordered events on open and are published only after a durable append.
pub struct SqliteMarketTradeProjection {
    store: SqliteTradeEventStore,
    projection: MarketTradeProjection,
}

impl SqliteMarketTradeProjection {
    /// Opens a database, migrates its schema, and replays the instrument event history.
    ///
    /// `projection` must be newly constructed and have an empty ledger. Its calendar,
    /// timeframe, and out-of-session policy define the rebuilt OHLCV materialization.
    pub fn open(
        path: impl AsRef<Path>,
        projection: MarketTradeProjection,
    ) -> Result<Self, StorageError> {
        let instrument_id = projection.ledger().instrument_id().clone();
        let store = SqliteTradeEventStore::open(path, instrument_id)?;
        Self::recover(store, projection)
    }

    /// Creates an ephemeral in-memory SQLite journal; its history is lost when dropped.
    pub fn open_in_memory(projection: MarketTradeProjection) -> Result<Self, StorageError> {
        let instrument_id = projection.ledger().instrument_id().clone();
        let store = SqliteTradeEventStore::open_in_memory(instrument_id)?;
        Self::recover(store, projection)
    }

    /// Returns the current read-only trade ledger and OHLCV projection.
    pub const fn projection(&self) -> &MarketTradeProjection {
        &self.projection
    }

    /// Returns the ordered durable lifecycle history for this instrument.
    ///
    /// The returned vector is a snapshot; recovery uses the domain batch-replay path to materialize derived state once.
    pub fn event_history(&self) -> Result<Vec<MarketTradeEvent>, StorageError> {
        let mut events = Vec::new();
        self.store.replay_events(|_, event| {
            events.push(event);
            Ok(())
        })?;
        Ok(events)
    }

    /// Returns the number of durable lifecycle events for this instrument.
    pub fn event_count(&self) -> Result<usize, StorageError> {
        self.store.event_count()
    }

    /// Returns the number of durable provider-message keys for this instrument.
    pub fn provider_message_count(&self) -> Result<usize, StorageError> {
        self.store.provider_message_count()
    }

    /// Validates, durably appends, and publishes one lifecycle event.
    ///
    /// Domain validation and full OHLCV aggregation happen against a cloned candidate
    /// first. The in-memory projection is replaced only after SQLite commits the event.
    pub fn apply(
        &mut self,
        event: MarketTradeEvent,
    ) -> Result<MarketTradeProjectionUpdate, StorageError> {
        let mut candidate = self.projection.clone();
        let update = candidate.apply(event.clone())?;
        let append = self.store.append(&event)?;

        match (update.changed(), append) {
            (true, AppendDisposition::Appended) | (false, AppendDisposition::Duplicate) => {
                self.projection = candidate;
                Ok(update)
            }
            _ => Err(StorageError::ProjectionJournalMismatch),
        }
    }

    /// Creates and durably applies a new trade using the next per-instrument fallback sequence.
    ///
    /// The sequence is selected from the recovered high-water mark and becomes durable only
    /// with the event append. The per-instrument writer lock prevents another coordinator from
    /// allocating the same value between selection and commit. Failed validation or persistence
    /// does not consume the candidate sequence.
    pub fn apply_new_trade(
        &mut self,
        new_trade: NewTrade,
    ) -> Result<MarketTradeProjectionUpdate, StorageError> {
        let event = self.new_trade_event(new_trade)?;
        self.apply(event)
    }

    /// Creates and durably applies a new provider trade with fallback sequence allocation.
    ///
    /// The provider message key, canonical event, and high-water mark are committed atomically.
    /// Retrying the same key and input reuses the original event and sequence. Provider-supplied
    /// ordering values should instead be passed through `apply_ingested`.
    pub fn apply_ingested_new_trade(
        &mut self,
        key: ProviderMessageKey,
        new_trade: NewTrade,
    ) -> Result<IngestedTradeUpdate, StorageError> {
        if let Some(existing) = self.store.existing_provider_event(&key)? {
            let matches_request = match &existing {
                MarketTradeEvent::New {
                    trade_id,
                    revision,
                    source_identity,
                    trade,
                } => {
                    trade_id == &new_trade.trade_id
                        && *revision == new_trade.revision
                        && source_identity == &new_trade.source_identity
                        && trade.timestamp() == new_trade.timestamp
                        && trade.price() == new_trade.price
                        && trade.volume() == new_trade.volume
                }
                MarketTradeEvent::Corrected { .. } | MarketTradeEvent::Cancelled { .. } => false,
            };
            if !matches_request {
                return Err(StorageError::ProviderMessageConflict {
                    source_id: key.source_id().to_string(),
                    message_id: key.message_id().to_string(),
                });
            }
            return self.apply_ingested(key, existing);
        }

        let event = self.new_trade_event(new_trade)?;
        self.apply_ingested(key, event)
    }

    fn new_trade_event(&self, new_trade: NewTrade) -> Result<MarketTradeEvent, StorageError> {
        let sequence = self.store.next_trade_sequence()?;
        let trade = MarketTrade::new(
            new_trade.timestamp,
            sequence,
            new_trade.price,
            new_trade.volume,
        );
        Ok(MarketTradeEvent::New {
            trade_id: new_trade.trade_id,
            revision: new_trade.revision,
            source_identity: new_trade.source_identity,
            trade,
        })
    }

    /// Applies one normalized provider message with durable message-level deduplication.
    ///
    /// The provider message key and canonical lifecycle event are committed in one
    /// SQLite transaction. Replaying the same key and event is idempotent; reusing a
    /// key with different event content is rejected. A new message key that carries
    /// an already-journaled identical lifecycle event is also recorded without
    /// appending a duplicate event.
    pub fn apply_ingested(
        &mut self,
        key: ProviderMessageKey,
        event: MarketTradeEvent,
    ) -> Result<IngestedTradeUpdate, StorageError> {
        self.store.validate_provider_message(&key, &event)?;
        let mut candidate = self.projection.clone();
        let update = candidate.apply(event.clone())?;
        let disposition = self.store.append_ingested(&key, &event)?;

        match (update.changed(), disposition) {
            (true, IngestedTradeDisposition::Appended) => self.projection = candidate,
            (
                false,
                IngestedTradeDisposition::DuplicateMessage
                | IngestedTradeDisposition::DuplicateEvent,
            ) => {}
            _ => return Err(StorageError::ProjectionJournalMismatch),
        }

        Ok(IngestedTradeUpdate {
            projection_update: update,
            disposition,
        })
    }

    fn recover(
        store: SqliteTradeEventStore,
        projection: MarketTradeProjection,
    ) -> Result<Self, StorageError> {
        if projection.ledger().identity_count() != 0 {
            return Err(StorageError::NonEmptyProjection);
        }

        let mut rows = Vec::new();
        store.replay_events(|sequence, event| {
            rows.push((sequence, event));
            Ok(())
        })?;
        let (sequences, events): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
        let mut recovered = projection;
        recovered.replay(events).map_err(|error| match error {
            candela_domain::market_data::MarketTradeProjectionReplayError::Ledger(replay_error) => {
                let sequence = sequences.get(replay_error.event_index()).copied();
                StorageError::RecoveryProjection {
                    sequence,
                    source: replay_error.into_source(),
                }
            }
            candela_domain::market_data::MarketTradeProjectionReplayError::Aggregation(source) => {
                StorageError::RecoveryAggregation(source)
            }
        })?;
        store.validate_trade_sequence_state()?;
        Ok(Self {
            store,
            projection: recovered,
        })
    }
}
