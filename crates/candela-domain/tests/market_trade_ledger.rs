use candela_domain::{
    instrument::InstrumentId,
    market_data::{
        ExternalTradeId, MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId,
        MarketTradeLedger, MarketTradeLedgerDisposition, MarketTradeLedgerError, Price,
        TradeRevision, TradeSequence, TradeSourceId, TradeSourceIdentity, Volume,
    },
};

fn ledger() -> MarketTradeLedger {
    MarketTradeLedger::new(InstrumentId::new("instrument-1").unwrap())
}

fn trade(timestamp: i128, sequence: u64, price: &str, volume: &str) -> MarketTrade {
    MarketTrade::new(
        MarketTimestamp::from_unix_nanoseconds(timestamp).unwrap(),
        TradeSequence::new(sequence),
        price.parse::<Price>().unwrap(),
        volume.parse::<Volume>().unwrap(),
    )
}

fn id(value: &str) -> MarketTradeId {
    MarketTradeId::new(value).unwrap()
}

fn revision(value: u64) -> TradeRevision {
    TradeRevision::new(value).unwrap()
}

fn source(feed: &str, external: &str) -> TradeSourceIdentity {
    TradeSourceIdentity::new(
        TradeSourceId::new(feed).unwrap(),
        ExternalTradeId::new(external).unwrap(),
    )
}

fn new_event(trade_id: &str, trade: MarketTrade) -> MarketTradeEvent {
    MarketTradeEvent::New {
        trade_id: id(trade_id),
        revision: revision(1),
        source_identity: None,
        trade,
    }
}

fn correction(trade_id: &str, rev: u64, trade: MarketTrade) -> MarketTradeEvent {
    MarketTradeEvent::Corrected {
        trade_id: id(trade_id),
        revision: revision(rev),
        source_identity: None,
        trade,
    }
}

#[test]
fn applies_new_event_and_exact_replay_is_idempotent() {
    let mut ledger = ledger();
    let event = new_event("trade-a", trade(10, 1, "10.25", "2"));

    let applied = ledger.apply(event.clone()).unwrap();
    let replay = ledger.apply(event).unwrap();

    assert_eq!(applied.disposition(), MarketTradeLedgerDisposition::Applied);
    assert_eq!(
        replay.disposition(),
        MarketTradeLedgerDisposition::Duplicate
    );
    assert_eq!(ledger.identity_count(), 1);
    assert_eq!(ledger.active_count(), 1);
    assert_eq!(ledger.series().trades(), &[trade(10, 1, "10.25", "2")]);
}

#[test]
fn rejects_invalid_initial_revision_unknown_ids_and_stale_revisions() {
    let mut ledger = ledger();
    let invalid_initial = MarketTradeEvent::New {
        trade_id: id("trade-a"),
        revision: revision(2),
        source_identity: None,
        trade: trade(10, 1, "10", "1"),
    };
    assert!(matches!(
        ledger.apply(invalid_initial),
        Err(MarketTradeLedgerError::InvalidInitialRevision { .. })
    ));
    assert!(matches!(
        ledger.apply(correction("missing", 2, trade(10, 1, "10", "1"))),
        Err(MarketTradeLedgerError::UnknownTrade)
    ));

    ledger
        .apply(new_event("trade-a", trade(10, 1, "10", "1")))
        .unwrap();
    ledger
        .apply(correction("trade-a", 4, trade(20, 2, "11", "1")))
        .unwrap();
    assert!(matches!(
        ledger.apply(correction("trade-a", 3, trade(30, 3, "12", "1"))),
        Err(MarketTradeLedgerError::StaleRevision { .. })
    ));
    assert_eq!(ledger.revision(&id("trade-a")), Some(revision(4)));
}

#[test]
fn same_revision_with_different_content_is_a_conflict() {
    let mut ledger = ledger();
    ledger
        .apply(new_event("trade-a", trade(10, 1, "10", "1")))
        .unwrap();

    let conflicting = MarketTradeEvent::New {
        trade_id: id("trade-a"),
        revision: revision(1),
        source_identity: None,
        trade: trade(10, 1, "99", "1"),
    };
    assert!(matches!(
        ledger.apply(conflicting),
        Err(MarketTradeLedgerError::RevisionConflict { .. })
    ));
    assert_eq!(ledger.series().trades(), &[trade(10, 1, "10", "1")]);
}

#[test]
fn correction_moves_trade_to_new_order_key_and_reports_both_values() {
    let mut ledger = ledger();
    let original = trade(20, 2, "10", "1");
    let corrected = trade(5, 8, "12", "3");
    ledger.apply(new_event("trade-a", original)).unwrap();

    let update = ledger.apply(correction("trade-a", 2, corrected)).unwrap();

    assert_eq!(update.previous_trade(), Some(original));
    assert_eq!(update.current_trade(), Some(corrected));
    assert_eq!(ledger.series().trades(), &[corrected]);
}

#[test]
fn order_key_collision_rolls_back_every_part_of_the_event() {
    let mut ledger = ledger();
    let first = trade(10, 1, "10", "1");
    let second = trade(20, 2, "11", "1");
    ledger.apply(new_event("trade-a", first)).unwrap();
    ledger.apply(new_event("trade-b", second)).unwrap();
    let before = ledger.clone();

    let error = ledger.apply(correction("trade-b", 2, trade(10, 1, "12", "2")));

    assert!(matches!(
        error,
        Err(MarketTradeLedgerError::DuplicateOrderKey { .. })
    ));
    assert_eq!(ledger, before);
    assert_eq!(ledger.revision(&id("trade-b")), Some(revision(1)));
}

#[test]
fn source_identity_is_namespaced_unique_and_immutable() {
    let mut ledger = ledger();
    let source_a = source("feed-a", "external-1");
    let source_b = source("feed-b", "external-1");
    ledger
        .apply(MarketTradeEvent::New {
            trade_id: id("trade-a"),
            revision: revision(1),
            source_identity: Some(source_a.clone()),
            trade: trade(10, 1, "10", "1"),
        })
        .unwrap();
    ledger
        .apply(MarketTradeEvent::New {
            trade_id: id("trade-b"),
            revision: revision(1),
            source_identity: Some(source_b.clone()),
            trade: trade(20, 2, "11", "1"),
        })
        .unwrap();

    assert_eq!(ledger.resolve_source(&source_a), Some(&id("trade-a")));
    assert_eq!(ledger.resolve_source(&source_b), Some(&id("trade-b")));
    assert!(matches!(
        ledger.apply(MarketTradeEvent::Corrected {
            trade_id: id("trade-a"),
            revision: revision(2),
            source_identity: Some(source_b),
            trade: trade(11, 3, "12", "1"),
        }),
        Err(MarketTradeLedgerError::SourceIdentityConflict)
            | Err(MarketTradeLedgerError::SourceIdentityInUse)
    ));
}

#[test]
fn cancellation_keeps_tombstone_and_prevents_reactivation() {
    let mut ledger = ledger();
    let original = trade(10, 1, "10", "1");
    ledger.apply(new_event("trade-a", original)).unwrap();

    let cancelled = ledger
        .apply(MarketTradeEvent::Cancelled {
            trade_id: id("trade-a"),
            revision: revision(2),
            source_identity: None,
        })
        .unwrap();

    assert_eq!(cancelled.previous_trade(), Some(original));
    assert_eq!(cancelled.current_trade(), None);
    assert_eq!(ledger.active_count(), 0);
    assert_eq!(ledger.identity_count(), 1);
    assert_eq!(ledger.revision(&id("trade-a")), Some(revision(2)));
    assert!(matches!(
        ledger.apply(correction("trade-a", 3, trade(12, 2, "11", "1"))),
        Err(MarketTradeLedgerError::CancelledTrade)
    ));
    assert!(matches!(
        ledger.apply(new_event("trade-a", trade(12, 2, "11", "1"))),
        Err(MarketTradeLedgerError::StaleRevision { .. })
    ));
}

#[test]
fn duplicate_cancellation_revision_replay_is_idempotent() {
    let mut ledger = ledger();
    ledger
        .apply(new_event("trade-a", trade(10, 1, "10", "1")))
        .unwrap();
    let event = MarketTradeEvent::Cancelled {
        trade_id: id("trade-a"),
        revision: revision(2),
        source_identity: None,
    };

    assert_eq!(
        ledger.apply(event.clone()).unwrap().disposition(),
        MarketTradeLedgerDisposition::Applied
    );
    assert_eq!(
        ledger.apply(event).unwrap().disposition(),
        MarketTradeLedgerDisposition::Duplicate
    );
}
#[test]
fn source_identity_cannot_be_claimed_by_two_canonical_ids() {
    let mut ledger = ledger();
    let shared_source = source("provider-a/feed", "execution-7");
    ledger
        .apply(MarketTradeEvent::New {
            trade_id: id("trade-a"),
            revision: revision(1),
            source_identity: Some(shared_source.clone()),
            trade: trade(10, 1, "10", "1"),
        })
        .unwrap();
    let before = ledger.clone();

    let result = ledger.apply(MarketTradeEvent::New {
        trade_id: id("trade-b"),
        revision: revision(1),
        source_identity: Some(shared_source),
        trade: trade(20, 2, "11", "1"),
    });

    assert_eq!(result, Err(MarketTradeLedgerError::SourceIdentityInUse));
    assert_eq!(ledger, before);
}

#[test]
fn replaying_the_same_event_log_builds_the_same_ledger_state() {
    let events = vec![
        new_event("trade-a", trade(20, 2, "10", "1")),
        new_event("trade-b", trade(30, 3, "11", "2")),
        correction("trade-a", 3, trade(10, 8, "12", "4")),
    ];
    let mut first = ledger();
    let mut replay = ledger();

    for event in events.iter().cloned() {
        first.apply(event).unwrap();
    }
    for event in events {
        replay.apply(event).unwrap();
    }

    assert_eq!(first, replay);
    assert_eq!(
        first.series().trades(),
        &[trade(10, 8, "12", "4"), trade(30, 3, "11", "2")]
    );
}

#[test]
fn batch_replay_matches_sequential_application_and_accepts_exact_duplicates() {
    let first = new_event("trade-a", trade(10, 1, "10", "1"));
    let events = vec![
        first.clone(),
        first,
        new_event("trade-b", trade(20, 2, "11", "2")),
        correction("trade-a", 2, trade(5, 8, "12", "3")),
        MarketTradeEvent::Cancelled {
            trade_id: id("trade-b"),
            revision: revision(2),
            source_identity: None,
        },
    ];
    let mut sequential = ledger();
    for event in events.iter().cloned() {
        sequential.apply(event).unwrap();
    }
    let mut replayed = ledger();

    replayed.replay(events).unwrap();

    assert_eq!(replayed, sequential);
}

#[test]
fn batch_replay_rolls_back_and_reports_intermediate_order_key_conflicts() {
    let mut replayed = ledger();
    let before = replayed.clone();
    let events = vec![
        new_event("trade-a", trade(10, 1, "10", "1")),
        new_event("trade-b", trade(10, 1, "11", "1")),
        correction("trade-b", 2, trade(20, 2, "12", "1")),
    ];

    let error = replayed.replay(events).unwrap_err();

    assert_eq!(error.event_index(), 1);
    assert!(matches!(
        error.source(),
        MarketTradeLedgerError::DuplicateOrderKey { .. }
    ));
    assert_eq!(replayed, before);
}
