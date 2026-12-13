use candela_domain::{instrument::InstrumentId, market_data::TradeSequence};
use rusqlite::{Connection, OptionalExtension, params};

use crate::error::StorageError;

pub(crate) fn migrate(transaction: &rusqlite::Transaction<'_>) -> Result<(), StorageError> {
    transaction.execute_batch(
        "CREATE TABLE instrument_trade_sequences (
            instrument_id TEXT PRIMARY KEY NOT NULL,
            high_water_mark TEXT NOT NULL
        );",
    )?;

    let mut statement = transaction.prepare(
        "SELECT instrument_id, trade_sequence
         FROM market_trade_events
         WHERE trade_sequence IS NOT NULL
         ORDER BY instrument_id ASC, event_sequence ASC",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut high_water_marks = std::collections::BTreeMap::<String, u64>::new();
    for row in rows {
        let (instrument_id, sequence_text) = row?;
        let sequence = parse_sequence(&sequence_text)?;
        high_water_marks
            .entry(instrument_id)
            .and_modify(|current| *current = (*current).max(sequence))
            .or_insert(sequence);
    }
    drop(statement);

    for (instrument_id, high_water_mark) in high_water_marks {
        transaction.execute(
            "INSERT INTO instrument_trade_sequences (instrument_id, high_water_mark)
             VALUES (?1, ?2)",
            params![instrument_id, high_water_mark.to_string()],
        )?;
    }
    Ok(())
}

pub(crate) fn next(
    connection: &Connection,
    instrument_id: &InstrumentId,
) -> Result<TradeSequence, StorageError> {
    let current = connection
        .query_row(
            "SELECT high_water_mark FROM instrument_trade_sequences WHERE instrument_id = ?1",
            [instrument_id.as_str()],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .as_deref()
        .map(parse_sequence)
        .transpose()?
        .unwrap_or(0);
    let next = current
        .checked_add(1)
        .ok_or_else(|| StorageError::TradeSequenceExhausted {
            instrument_id: instrument_id.to_string(),
        })?;
    Ok(TradeSequence::new(next))
}

pub(crate) fn advance(
    transaction: &rusqlite::Transaction<'_>,
    instrument_id: &InstrumentId,
    sequence_text: Option<&str>,
) -> Result<(), StorageError> {
    let Some(sequence_text) = sequence_text else {
        return Ok(());
    };
    let sequence = parse_sequence(sequence_text)?;
    let current = transaction
        .query_row(
            "SELECT high_water_mark FROM instrument_trade_sequences WHERE instrument_id = ?1",
            [instrument_id.as_str()],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let high_water_mark = current
        .as_deref()
        .map(parse_sequence)
        .transpose()?
        .unwrap_or(0)
        .max(sequence);
    transaction.execute(
        "INSERT INTO instrument_trade_sequences (instrument_id, high_water_mark)
         VALUES (?1, ?2)
         ON CONFLICT(instrument_id) DO UPDATE SET high_water_mark = excluded.high_water_mark",
        params![instrument_id.as_str(), high_water_mark.to_string()],
    )?;
    Ok(())
}

pub(crate) fn validate(
    connection: &Connection,
    instrument_id: &InstrumentId,
) -> Result<(), StorageError> {
    let persisted = connection
        .query_row(
            "SELECT high_water_mark FROM instrument_trade_sequences WHERE instrument_id = ?1",
            [instrument_id.as_str()],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .as_deref()
        .map(parse_sequence)
        .transpose()?;
    let mut statement = connection.prepare(
        "SELECT trade_sequence FROM market_trade_events
         WHERE instrument_id = ?1 AND trade_sequence IS NOT NULL",
    )?;
    let rows = statement.query_map([instrument_id.as_str()], |row| row.get::<_, String>(0))?;
    let mut observed = None::<u64>;
    for row in rows {
        let sequence = parse_sequence(&row?)?;
        observed = Some(observed.map_or(sequence, |current| current.max(sequence)));
    }
    if persisted != observed {
        return Err(StorageError::TradeSequenceStateMismatch {
            instrument_id: instrument_id.to_string(),
        });
    }
    Ok(())
}

fn parse_sequence(value: &str) -> Result<u64, StorageError> {
    let sequence = value
        .parse::<u64>()
        .map_err(|_| StorageError::InvalidTradeSequenceState)?;
    if sequence.to_string() != value {
        return Err(StorageError::InvalidTradeSequenceState);
    }
    Ok(sequence)
}
