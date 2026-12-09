use super::*;
use crate::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, InstrumentKind, ListingStatusCatalogError,
        ListingStatusSnapshot, TradingStatus,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::MarketTimestamp,
};

fn listing() -> InstrumentListing {
    InstrumentListing::new(
        InstrumentId::new("instrument:btc-usdt").unwrap(),
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Spot,
    )
}

fn catalog_with_listing() -> MarketCatalog {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(
            Asset::new(
                AssetId::new("asset:btc").unwrap(),
                AssetCode::new("BTC").unwrap(),
                "Bitcoin",
            )
            .unwrap(),
        )
        .unwrap();
    catalog
        .register_asset(
            Asset::new(
                AssetId::new("asset:usdt").unwrap(),
                AssetCode::new("USDT").unwrap(),
                "Tether",
            )
            .unwrap(),
        )
        .unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            InstrumentId::new("instrument:btc-usdt").unwrap(),
            InstrumentKind::Spot,
            AssetId::new("asset:btc").unwrap(),
            AssetId::new("asset:usdt").unwrap(),
        ))
        .unwrap();
    catalog.add_listing(listing()).unwrap();
    catalog
}

fn status(at: i128, value: TradingStatus) -> ListingStatusSnapshot {
    ListingStatusSnapshot::new(
        listing(),
        MarketTimestamp::from_unix_nanoseconds(at).unwrap(),
        value,
    )
}

#[test]
fn listing_status_history_is_independent_of_trading_rules() {
    let mut catalog = catalog_with_listing();
    let first = status(100, TradingStatus::Trading);
    let second = status(200, TradingStatus::Suspended);

    assert_eq!(catalog.append_listing_status(first.clone()), Ok(true));
    assert_eq!(catalog.append_listing_status(first.clone()), Ok(false));
    assert_eq!(catalog.append_listing_status(second.clone()), Ok(true));
    assert_eq!(catalog.current_listing_status(&listing()), Some(&second));
    assert_eq!(catalog.listing_status_history(&listing()).count(), 2);
    assert_eq!(catalog.listing_status_listing_count(), 1);
    assert_eq!(catalog.listing_status_snapshot_count(), 2);
    assert_eq!(catalog.trading_rules_snapshot_count(), 0);
}

#[test]
fn listing_status_rejects_conflicting_same_time_and_stale_observations() {
    let mut catalog = catalog_with_listing();
    catalog
        .append_listing_status(status(200, TradingStatus::Trading))
        .unwrap();

    assert_eq!(
        catalog.append_listing_status(status(200, TradingStatus::Suspended)),
        Err(MarketCatalogError::ListingStatus(
            ListingStatusCatalogError::ObservationConflict,
        )),
    );
    assert_eq!(
        catalog.append_listing_status(status(100, TradingStatus::Delisted)),
        Err(MarketCatalogError::ListingStatus(
            ListingStatusCatalogError::StaleObservation,
        )),
    );
    assert_eq!(catalog.listing_status_snapshot_count(), 1);
}

#[test]
fn listing_status_requires_an_exact_registered_listing() {
    let mut catalog = catalog_with_listing();
    let unknown = InstrumentListing::new(
        InstrumentId::new("instrument:btc-usdt").unwrap(),
        Exchange::Bybit,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Spot,
    );
    let snapshot = ListingStatusSnapshot::new(
        unknown,
        MarketTimestamp::from_unix_nanoseconds(100).unwrap(),
        TradingStatus::Trading,
    );

    assert_eq!(
        catalog.append_listing_status(snapshot),
        Err(MarketCatalogError::ListingStatus(
            ListingStatusCatalogError::UnknownListing,
        )),
    );
    assert_eq!(catalog.listing_status_snapshot_count(), 0);
}
