#![allow(dead_code)]

use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use candela_domain::{
    instrument::InstrumentId,
    market_calendar::{
        DstDisambiguation, LocalTime, MarketCalendar, SessionEndDay, SessionTemplate, TimeZoneId,
        TradingDays, Weekday,
    },
    market_data::{
        ExternalTradeId, MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId,
        MarketTradeProjection, OutOfSessionTradePolicy, Price, TradeRevision, TradeSequence,
        TradeSourceId, TradeSourceIdentity, Volume,
    },
    timeframe::Timeframe,
};

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

pub fn database_path() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_nanos();
    std::env::temp_dir().join(format!(
        "candela-storage-{}-{nonce}-{}.sqlite",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::Relaxed)
    ))
}

pub fn remove_database(path: &PathBuf) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(format!("{}-wal", path.display()));
    let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    if let (Some(parent), Some(file_name)) = (path.parent(), path.file_name()) {
        let prefix = format!("{}.", file_name.to_string_lossy());
        if let Ok(entries) = std::fs::read_dir(parent) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with(&prefix) && name.ends_with(".writer.lock") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
}

pub fn projection(instrument: &str) -> MarketTradeProjection {
    projection_with_policy(instrument, OutOfSessionTradePolicy::Reject)
}

pub fn projection_with_policy(
    instrument: &str,
    policy: OutOfSessionTradePolicy,
) -> MarketTradeProjection {
    let timezone = TimeZoneId::new("Etc/UTC").unwrap();
    let session = SessionTemplate::new(
        timezone,
        TradingDays::new([Weekday::Monday]).unwrap(),
        LocalTime::new(9, 0, 0).unwrap(),
        LocalTime::new(12, 0, 0).unwrap(),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    MarketTradeProjection::new(
        InstrumentId::new(instrument).unwrap(),
        MarketCalendar::new([session]).unwrap(),
        Timeframe::fixed(Duration::from_secs(60 * 60)).unwrap(),
        policy,
    )
}

pub fn trade(at: &str, sequence: u64, price: &str, volume: &str) -> MarketTrade {
    MarketTrade::new(
        at.parse::<MarketTimestamp>().unwrap(),
        TradeSequence::new(sequence),
        price.parse::<Price>().unwrap(),
        volume.parse::<Volume>().unwrap(),
    )
}

pub fn source_identity(external_id: &str) -> TradeSourceIdentity {
    TradeSourceIdentity::new(
        TradeSourceId::new("feed-primary").unwrap(),
        ExternalTradeId::new(external_id).unwrap(),
    )
}

pub fn new_event(id: &str, trade: MarketTrade) -> MarketTradeEvent {
    MarketTradeEvent::New {
        trade_id: MarketTradeId::new(id).unwrap(),
        revision: TradeRevision::new(1).unwrap(),
        source_identity: Some(source_identity(id)),
        trade,
    }
}

pub fn correction(id: &str, revision: u64, trade: MarketTrade) -> MarketTradeEvent {
    MarketTradeEvent::Corrected {
        trade_id: MarketTradeId::new(id).unwrap(),
        revision: TradeRevision::new(revision).unwrap(),
        source_identity: Some(source_identity(id)),
        trade,
    }
}
