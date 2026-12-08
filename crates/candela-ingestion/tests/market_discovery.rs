use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, InstrumentId, InstrumentKind, InstrumentListing,
        MarketCatalog, Symbol,
    },
    market::{AssetCode, Exchange, MarketProduct},
};
use candela_ingestion::{DiscoveredInstrument, DiscoveryApplyError, MarketDiscoveryBatch};

fn discovery(instrument_id: &str, base_asset_id: &str, symbol: &str) -> DiscoveredInstrument {
    let base = Asset::new(
        AssetId::new(base_asset_id).unwrap(),
        AssetCode::new("BTC").unwrap(),
        "Bitcoin",
    )
    .unwrap();
    let quote = Asset::new(
        AssetId::new("asset:usdt").unwrap(),
        AssetCode::new("USDT").unwrap(),
        "Tether",
    )
    .unwrap();
    let instrument = CanonicalInstrument::new(
        InstrumentId::new(instrument_id).unwrap(),
        InstrumentKind::Spot,
        AssetId::new(base_asset_id).unwrap(),
        AssetId::new("asset:usdt").unwrap(),
    );
    let listing = InstrumentListing::new(
        InstrumentId::new(instrument_id).unwrap(),
        Exchange::Binance,
        Symbol::new(symbol).unwrap(),
        MarketProduct::Spot,
    );
    DiscoveredInstrument::new(vec![base, quote], instrument, listing, None)
}

#[test]
fn applies_normalized_discovery_and_exact_replay_idempotently() {
    let mut catalog = MarketCatalog::new();
    let batch = MarketDiscoveryBatch::new(vec![discovery(
        "instrument:btc-usdt-spot",
        "asset:bitcoin",
        "BTCUSDT",
    )]);

    let first = batch.clone().apply(&mut catalog).unwrap();
    assert_eq!(first.assets_registered, 2);
    assert_eq!(first.instruments_registered, 1);
    assert_eq!(first.listings_processed, 1);
    assert_eq!(first.records_processed, 1);
    assert_eq!(catalog.asset_count(), 2);
    assert_eq!(catalog.instrument_count(), 1);
    assert_eq!(catalog.listing_count(), 1);

    let replay = batch.apply(&mut catalog).unwrap();
    assert_eq!(replay.assets_registered, 0);
    assert_eq!(replay.instruments_registered, 0);
    assert_eq!(replay.listings_processed, 1);
    assert_eq!(catalog.listing_count(), 1);
}

#[test]
fn failed_batch_rolls_back_earlier_records_and_reports_failing_index() {
    let mut catalog = MarketCatalog::new();
    let batch = MarketDiscoveryBatch::new(vec![
        discovery("instrument:btc-usdt-spot", "asset:bitcoin", "BTCUSDT"),
        discovery(
            "instrument:conflicting-identity",
            "asset:bitcoin",
            "BTCUSDT",
        ),
    ]);

    let error = batch.apply(&mut catalog).unwrap_err();
    assert!(matches!(
        error,
        DiscoveryApplyError::Domain {
            record_index: 1,
            ..
        }
    ));
    assert_eq!(catalog.asset_count(), 0);
    assert_eq!(catalog.instrument_count(), 0);
    assert_eq!(catalog.listing_count(), 0);
}

#[test]
fn empty_batch_is_a_noop() {
    let mut catalog = MarketCatalog::new();
    let outcome = MarketDiscoveryBatch::default().apply(&mut catalog).unwrap();
    assert_eq!(outcome.records_processed, 0);
    assert_eq!(catalog, MarketCatalog::new());
}
