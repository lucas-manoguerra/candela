use candela_domain::{instrument::InstrumentId, market_data::MarketTradeEvent};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::{
    error::StorageError,
    event_codec,
    provider_message::{IngestedTradeDisposition, ProviderMessageKey},
    sqlite_store::read_event_row,
    trade_sequence_store,
};

pub(crate) fn existing_event(
    connection: &Connection,
    instrument_id: &InstrumentId,
    key: &ProviderMessageKey,
) -> Result<Option<MarketTradeEvent>, StorageError> {
    let existing = connection
        .query_row(
            "SELECT e.event_sequence, e.trade_id, e.revision, e.event_kind, e.source_id,
                    e.external_trade_id, e.timestamp_ns, e.trade_sequence, e.price, e.volume
             FROM provider_messages AS p
             JOIN market_trade_events AS e ON e.event_sequence = p.event_sequence
             WHERE p.instrument_id = ?1 AND p.source_id = ?2 AND p.message_id = ?3",
            params![
                instrument_id.as_str(),
                key.source_id().as_str(),
                key.message_id().as_str()
            ],
            read_event_row,
        )
        .optional()?;
    existing
        .map(|row| {
            let sequence = row.sequence;
            event_codec::decode(row).map_err(|source| StorageError::CorruptEvent {
                sequence,
                reason: source.to_string(),
            })
        })
        .transpose()
}

pub(crate) fn validate(
    connection: &Connection,
    instrument_id: &InstrumentId,
    key: &ProviderMessageKey,
    event: &MarketTradeEvent,
) -> Result<(), StorageError> {
    let existing = connection
        .query_row(
            "SELECT e.event_sequence, e.trade_id, e.revision, e.event_kind, e.source_id,
                    e.external_trade_id, e.timestamp_ns, e.trade_sequence, e.price, e.volume
             FROM provider_messages AS p
             JOIN market_trade_events AS e ON e.event_sequence = p.event_sequence
             WHERE p.instrument_id = ?1 AND p.source_id = ?2 AND p.message_id = ?3",
            params![
                instrument_id.as_str(),
                key.source_id().as_str(),
                key.message_id().as_str()
            ],
            read_event_row,
        )
        .optional()?;

    if let Some(existing) = existing {
        let sequence = existing.sequence;
        let persisted =
            event_codec::decode(existing).map_err(|source| StorageError::CorruptEvent {
                sequence,
                reason: source.to_string(),
            })?;
        if persisted != *event {
            return Err(StorageError::ProviderMessageConflict {
                source_id: key.source_id().to_string(),
                message_id: key.message_id().to_string(),
            });
        }
    }
    Ok(())
}

pub(crate) fn append(
    connection: &mut Connection,
    instrument_id: &InstrumentId,
    key: &ProviderMessageKey,
    event: &MarketTradeEvent,
) -> Result<IngestedTradeDisposition, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;

    let existing = transaction
        .query_row(
            "SELECT e.event_sequence, e.trade_id, e.revision, e.event_kind, e.source_id,
                    e.external_trade_id, e.timestamp_ns, e.trade_sequence, e.price, e.volume
             FROM provider_messages AS p
             JOIN market_trade_events AS e ON e.event_sequence = p.event_sequence
             WHERE p.instrument_id = ?1 AND p.source_id = ?2 AND p.message_id = ?3",
            params![
                instrument_id.as_str(),
                key.source_id().as_str(),
                key.message_id().as_str()
            ],
            read_event_row,
        )
        .optional()?;

    if let Some(existing) = existing {
        let sequence = existing.sequence;
        let persisted =
            event_codec::decode(existing).map_err(|source| StorageError::CorruptEvent {
                sequence,
                reason: source.to_string(),
            })?;
        if persisted != *event {
            return Err(StorageError::ProviderMessageConflict {
                source_id: key.source_id().to_string(),
                message_id: key.message_id().to_string(),
            });
        }
        transaction.commit()?;
        return Ok(IngestedTradeDisposition::DuplicateMessage);
    }

    let encoded = event_codec::encode(event);
    let changed = transaction.execute(
        "INSERT OR IGNORE INTO market_trade_events (
            instrument_id, trade_id, revision, event_kind, source_id,
            external_trade_id, timestamp_ns, trade_sequence, price, volume
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            instrument_id.as_str(),
            encoded.trade_id,
            encoded.revision,
            encoded.event_kind,
            encoded.source_id,
            encoded.external_trade_id,
            encoded.timestamp_ns,
            encoded.trade_sequence,
            encoded.price,
            encoded.volume,
        ],
    )?;

    let (event_sequence, disposition) = if changed == 1 {
        (
            transaction.last_insert_rowid(),
            IngestedTradeDisposition::Appended,
        )
    } else {
        let existing = transaction
            .query_row(
                "SELECT event_sequence, trade_id, revision, event_kind, source_id,
                        external_trade_id, timestamp_ns, trade_sequence, price, volume
                 FROM market_trade_events
                 WHERE instrument_id = ?1 AND trade_id = ?2 AND revision = ?3",
                params![instrument_id.as_str(), encoded.trade_id, encoded.revision],
                read_event_row,
            )
            .optional()?;

        let Some(existing) = existing else {
            return Err(StorageError::IgnoredJournalInsert);
        };
        let sequence = existing.sequence;
        let persisted =
            event_codec::decode(existing).map_err(|source| StorageError::CorruptEvent {
                sequence,
                reason: source.to_string(),
            })?;
        if persisted != *event {
            return Err(StorageError::EventRevisionConflict {
                trade_id: encoded.trade_id,
                revision: encoded.revision,
            });
        }
        (sequence, IngestedTradeDisposition::DuplicateEvent)
    };

    if disposition == IngestedTradeDisposition::Appended {
        trade_sequence_store::advance(
            &transaction,
            instrument_id,
            encoded.trade_sequence.as_deref(),
        )?;
    }

    transaction.execute(
        "INSERT INTO provider_messages (
            instrument_id, source_id, message_id, event_sequence
         ) VALUES (?1, ?2, ?3, ?4)",
        params![
            instrument_id.as_str(),
            key.source_id().as_str(),
            key.message_id().as_str(),
            event_sequence
        ],
    )?;
    transaction.commit()?;
    Ok(disposition)
}

pub(crate) fn count(
    connection: &Connection,
    instrument_id: &InstrumentId,
) -> Result<usize, StorageError> {
    let count = connection.query_row(
        "SELECT COUNT(*) FROM provider_messages WHERE instrument_id = ?1",
        [instrument_id.as_str()],
        |row| row.get::<_, i64>(0),
    )?;
    usize::try_from(count).map_err(|_| StorageError::InvalidProviderMessageCount)
}
