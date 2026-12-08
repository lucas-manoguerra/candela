use candela_domain::market_data::{
    ExternalTradeId, MarketTimestamp, MarketTrade, MarketTradeEvent, MarketTradeId, Price,
    TradeRevision, TradeSequence, TradeSourceId, TradeSourceIdentity, Volume,
};

fn trade(timestamp: i128, sequence: u64) -> MarketTrade {
    MarketTrade::new(
        MarketTimestamp::from_unix_nanoseconds(timestamp).unwrap(),
        TradeSequence::new(sequence),
        "125.50".parse::<Price>().unwrap(),
        "3.25".parse::<Volume>().unwrap(),
    )
}

#[test]
fn external_trade_identity_is_namespaced_by_its_source() {
    let first = TradeSourceIdentity::new(
        TradeSourceId::new("provider-a/feed-1").unwrap(),
        ExternalTradeId::new("trade-42").unwrap(),
    );
    let second = TradeSourceIdentity::new(
        TradeSourceId::new("provider-b/feed-1").unwrap(),
        ExternalTradeId::new("trade-42").unwrap(),
    );

    assert_ne!(first, second);
}

#[test]
fn lifecycle_events_keep_identity_independent_of_the_trade_order_key() {
    let trade_id = MarketTradeId::new("canonical-trade-7").unwrap();
    let source = TradeSourceIdentity::new(
        TradeSourceId::new("provider-a/feed-1").unwrap(),
        ExternalTradeId::new("trade-42").unwrap(),
    );
    let initial = MarketTradeEvent::New {
        trade_id: trade_id.clone(),
        revision: TradeRevision::new(1).unwrap(),
        source_identity: Some(source.clone()),
        trade: trade(100, 1),
    };
    let correction = MarketTradeEvent::Corrected {
        trade_id: trade_id.clone(),
        revision: TradeRevision::new(2).unwrap(),
        source_identity: Some(source),
        trade: trade(50, 8),
    };

    assert_eq!(initial.trade_id(), correction.trade_id());
    assert!(correction.revision() > initial.revision());
    assert_ne!(
        match initial {
            MarketTradeEvent::New { trade, .. } => trade.timestamp(),
            _ => unreachable!(),
        },
        match correction {
            MarketTradeEvent::Corrected { trade, .. } => trade.timestamp(),
            _ => unreachable!(),
        }
    );
}

#[test]
fn cancellation_has_no_trade_payload() {
    let event = MarketTradeEvent::Cancelled {
        trade_id: MarketTradeId::new("canonical-trade-7").unwrap(),
        revision: TradeRevision::new(3).unwrap(),
        source_identity: None,
    };

    assert_eq!(event.revision().value(), 3);
    assert!(event.source_identity().is_none());
    assert!(matches!(event, MarketTradeEvent::Cancelled { .. }));
}
