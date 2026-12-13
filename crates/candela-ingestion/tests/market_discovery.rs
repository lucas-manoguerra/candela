use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, InstrumentId, InstrumentKind, InstrumentListing,
        ListingStatusSnapshot, MarketCatalog, Symbol, TradingStatus,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::MarketTimestamp,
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
        discovery("instrument:btc-usdt-spot", "asset:bitcoin", "BTCUSDT").with_listing_status(
            ListingStatusSnapshot::new(
                InstrumentListing::new(
                    InstrumentId::new("instrument:btc-usdt-spot").unwrap(),
                    Exchange::Binance,
                    Symbol::new("BTCUSDT").unwrap(),
                    MarketProduct::Spot,
                ),
                MarketTimestamp::from_unix_nanoseconds(100).unwrap(),
                TradingStatus::Trading,
            ),
        ),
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
    assert_eq!(catalog.listing_status_snapshot_count(), 0);
}

#[test]
fn discovery_batch_applies_listing_status_without_generic_trading_rules() {
    let mut catalog = MarketCatalog::new();
    let record = discovery("instrument:btc-usdt-spot", "asset:bitcoin", "BTCUSDT")
        .with_listing_status(ListingStatusSnapshot::new(
            InstrumentListing::new(
                InstrumentId::new("instrument:btc-usdt-spot").unwrap(),
                Exchange::Binance,
                Symbol::new("BTCUSDT").unwrap(),
                MarketProduct::Spot,
            ),
            MarketTimestamp::from_unix_nanoseconds(1_000).unwrap(),
            TradingStatus::Suspended,
        ));

    let outcome = MarketDiscoveryBatch::new(vec![record])
        .apply(&mut catalog)
        .unwrap();
    assert_eq!(outcome.listing_status_registered, 1);
    assert_eq!(catalog.trading_rules_snapshot_count(), 0);
    assert_eq!(
        catalog
            .current_listing_status(&InstrumentListing::new(
                InstrumentId::new("instrument:btc-usdt-spot").unwrap(),
                Exchange::Binance,
                Symbol::new("BTCUSDT").unwrap(),
                MarketProduct::Spot,
            ))
            .unwrap()
            .status(),
        TradingStatus::Suspended,
    );
}

#[test]
fn status_observation_must_match_its_discovery_listing() {
    let mut catalog = MarketCatalog::new();
    let record = discovery("instrument:btc-usdt-spot", "asset:bitcoin", "BTCUSDT")
        .with_listing_status(ListingStatusSnapshot::new(
            InstrumentListing::new(
                InstrumentId::new("instrument:btc-usdt-spot").unwrap(),
                Exchange::Bybit,
                Symbol::new("BTCUSDT").unwrap(),
                MarketProduct::Spot,
            ),
            MarketTimestamp::from_unix_nanoseconds(1_000).unwrap(),
            TradingStatus::Trading,
        ));

    assert_eq!(
        MarketDiscoveryBatch::new(vec![record]).apply(&mut catalog),
        Err(DiscoveryApplyError::ListingStatusMismatch { record_index: 0 }),
    );
    assert_eq!(catalog, MarketCatalog::new());
}

#[test]
fn empty_batch_is_a_noop() {
    let mut catalog = MarketCatalog::new();
    let outcome = MarketDiscoveryBatch::default().apply(&mut catalog).unwrap();
    assert_eq!(outcome.records_processed, 0);
    assert_eq!(catalog, MarketCatalog::new());
}
