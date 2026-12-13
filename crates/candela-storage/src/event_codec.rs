use candela_domain::market_data::{
    ExternalTradeId, MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId, Price,
    TradeRevision, TradeSequence, TradeSourceId, TradeSourceIdentity, Volume,
};
use thiserror::Error;

use crate::sqlite_store::StoredEventRow;

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("persisted market-trade event contains an invalid {field}")]
pub(crate) struct EventCodecError {
    field: &'static str,
}

impl EventCodecError {
    fn invalid(field: &'static str) -> Self {
        Self { field }
    }
}

pub(crate) struct EncodedEvent {
    pub(crate) trade_id: String,
    pub(crate) revision: String,
    pub(crate) event_kind: &'static str,
    pub(crate) source_id: Option<String>,
    pub(crate) external_trade_id: Option<String>,
    pub(crate) timestamp_ns: Option<String>,
    pub(crate) trade_sequence: Option<String>,
    pub(crate) price: Option<String>,
    pub(crate) volume: Option<String>,
}

pub(crate) fn encode(event: &MarketTradeEvent) -> EncodedEvent {
    let (event_kind, trade) = match event {
        MarketTradeEvent::New { trade, .. } => ("new", Some(*trade)),
        MarketTradeEvent::Corrected { trade, .. } => ("corrected", Some(*trade)),
        MarketTradeEvent::Cancelled { .. } => ("cancelled", None),
    };
    let source = event.source_identity();
    let (timestamp_ns, trade_sequence, price, volume) =
        trade.map_or((None, None, None, None), |trade| {
            (
                Some(trade.timestamp().as_unix_nanoseconds().to_string()),
                Some(trade.sequence().value().to_string()),
                Some(trade.price().to_string()),
                Some(trade.volume().to_string()),
            )
        });

    EncodedEvent {
        trade_id: event.trade_id().to_string(),
        revision: event.revision().value().to_string(),
        event_kind,
        source_id: source.map(|value| value.source().to_string()),
        external_trade_id: source.map(|value| value.external_trade_id().to_string()),
        timestamp_ns,
        trade_sequence,
        price,
        volume,
    }
}

pub(crate) fn decode(row: StoredEventRow) -> Result<MarketTradeEvent, EventCodecError> {
    let trade_id =
        MarketTradeId::new(row.trade_id).map_err(|_| EventCodecError::invalid("trade identity"))?;
    let revision_value = row
        .revision
        .parse::<u64>()
        .map_err(|_| EventCodecError::invalid("revision"))?;
    if revision_value.to_string() != row.revision {
        return Err(EventCodecError::invalid("non-canonical revision"));
    }
    let revision =
        TradeRevision::new(revision_value).map_err(|_| EventCodecError::invalid("revision"))?;
    let source_identity = match (row.source_id, row.external_trade_id) {
        (None, None) => None,
        (Some(source), Some(external)) => Some(TradeSourceIdentity::new(
            TradeSourceId::new(source).map_err(|_| EventCodecError::invalid("source identity"))?,
            ExternalTradeId::new(external)
                .map_err(|_| EventCodecError::invalid("external trade identity"))?,
        )),
        _ => return Err(EventCodecError::invalid("source identity pair")),
    };

    match row.event_kind.as_str() {
        "new" | "corrected" => {
            let trade = decode_trade(row.timestamp_ns, row.trade_sequence, row.price, row.volume)?;
            Ok(if row.event_kind == "new" {
                MarketTradeEvent::New {
                    trade_id,
                    revision,
                    source_identity,
                    trade,
                }
            } else {
                MarketTradeEvent::Corrected {
                    trade_id,
                    revision,
                    source_identity,
                    trade,
                }
            })
        }
        "cancelled" => {
            if row.timestamp_ns.is_some()
                || row.trade_sequence.is_some()
                || row.price.is_some()
                || row.volume.is_some()
            {
                return Err(EventCodecError::invalid("cancelled payload"));
            }
            Ok(MarketTradeEvent::Cancelled {
                trade_id,
                revision,
                source_identity,
            })
        }
        _ => Err(EventCodecError::invalid("event kind")),
    }
}

fn decode_trade(
    timestamp_ns: Option<String>,
    sequence: Option<String>,
    price: Option<String>,
    volume: Option<String>,
) -> Result<MarketTrade, EventCodecError> {
    let timestamp_text = timestamp_ns.ok_or_else(|| EventCodecError::invalid("timestamp"))?;
    let timestamp_value = timestamp_text
        .parse::<i128>()
        .map_err(|_| EventCodecError::invalid("timestamp"))?;
    if timestamp_value.to_string() != timestamp_text {
        return Err(EventCodecError::invalid("non-canonical timestamp"));
    }
    let timestamp = MarketTimestamp::from_unix_nanoseconds(timestamp_value)
        .map_err(|_| EventCodecError::invalid("timestamp"))?;
    let sequence_text = sequence.ok_or_else(|| EventCodecError::invalid("trade sequence"))?;
    let sequence = sequence_text
        .parse::<u64>()
        .map_err(|_| EventCodecError::invalid("trade sequence"))?;
    if sequence.to_string() != sequence_text {
        return Err(EventCodecError::invalid("non-canonical trade sequence"));
    }
    let price_text = price.ok_or_else(|| EventCodecError::invalid("price"))?;
    let price = price_text
        .parse::<Price>()
        .map_err(|_| EventCodecError::invalid("price"))?;
    if price.to_string() != price_text {
        return Err(EventCodecError::invalid("non-canonical price"));
    }
    let volume_text = volume.ok_or_else(|| EventCodecError::invalid("volume"))?;
    let volume = volume_text
        .parse::<Volume>()
        .map_err(|_| EventCodecError::invalid("volume"))?;
    if volume.to_string() != volume_text {
        return Err(EventCodecError::invalid("non-canonical volume"));
    }

    Ok(MarketTrade::new(
        timestamp,
        TradeSequence::new(sequence),
        price,
        volume,
    ))
}
