use candela_domain::instrument::{
    InstrumentId, InstrumentListing, ListingCatalog, ListingCatalogError, Symbol,
};
use candela_domain::market::{Exchange, MarketProduct};

fn identity(value: &str) -> InstrumentId {
    InstrumentId::new(value).unwrap()
}

fn listing(id: &InstrumentId, exchange: Exchange, symbol: &str) -> InstrumentListing {
    InstrumentListing::new(
        id.clone(),
        exchange,
        Symbol::new(symbol).unwrap(),
        MarketProduct::Spot,
    )
}

#[test]
fn catalog_requires_canonical_identity_before_listing_registration() {
    let id = identity("asset:bitcoin");
    let mut catalog = ListingCatalog::new();

    assert_eq!(
        catalog.add_listing(listing(&id, Exchange::Binance, "BTCUSDT")),
        Err(ListingCatalogError::UnknownInstrument(id))
    );
    assert_eq!(catalog.listing_count(), 0);
}

#[test]
fn catalog_resolves_exact_exchange_symbol_and_product() {
    let id = identity("asset:bitcoin");
    let mut catalog = ListingCatalog::new();
    catalog.register_instrument(id.clone());
    catalog
        .add_listing(listing(&id, Exchange::Binance, "BTCUSDT"))
        .unwrap();

    let found = catalog.find_listing(
        Exchange::Binance,
        &Symbol::new("BTCUSDT").unwrap(),
        &MarketProduct::Spot,
    );
    assert_eq!(found.unwrap().instrument_id(), &id);
    assert!(
        catalog
            .find_listing(
                Exchange::Okx,
                &Symbol::new("BTCUSDT").unwrap(),
                &MarketProduct::Spot,
            )
            .is_none()
    );
    assert!(
        catalog
            .find_listing(
                Exchange::Binance,
                &Symbol::new("btcusdt").unwrap(),
                &MarketProduct::Spot,
            )
            .is_none()
    );
}

#[test]
fn catalog_allows_same_symbol_for_different_products() {
    let id = identity("asset:bitcoin");
    let mut catalog = ListingCatalog::new();
    catalog.register_instrument(id.clone());
    catalog
        .add_listing(listing(&id, Exchange::Binance, "BTCUSDT"))
        .unwrap();
    let derivative = InstrumentListing::new(
        id.clone(),
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Derivative(candela_domain::market::DerivativeMarket::new(
            candela_domain::market::ContractKind::Perpetual,
            candela_domain::market::MarginModel::Linear,
            candela_domain::market::AssetCode::new("USDT").unwrap(),
            candela_domain::market::AssetCode::new("USDT").unwrap(),
        )),
    );
    catalog.add_listing(derivative).unwrap();

    assert_eq!(catalog.listing_count(), 2);
    assert_eq!(catalog.listings_for(&id).count(), 2);
}

#[test]
fn catalog_rejects_listing_key_collision_across_canonical_instruments() {
    let first = identity("asset:bitcoin");
    let second = identity("asset:wrapped-bitcoin");
    let mut catalog = ListingCatalog::new();
    catalog.register_instrument(first.clone());
    catalog.register_instrument(second.clone());
    catalog
        .add_listing(listing(&first, Exchange::Binance, "BTCUSDT"))
        .unwrap();

    assert_eq!(
        catalog.add_listing(listing(&second, Exchange::Binance, "BTCUSDT")),
        Err(ListingCatalogError::ListingConflict(first))
    );
    assert_eq!(catalog.listing_count(), 1);
}

#[test]
fn catalog_exact_replay_is_idempotent_and_registration_is_stable() {
    let id = identity("asset:bitcoin");
    let mut catalog = ListingCatalog::new();
    assert!(catalog.register_instrument(id.clone()));
    assert!(!catalog.register_instrument(id.clone()));

    let entry = listing(&id, Exchange::Binance, "BTCUSDT");
    catalog.add_listing(entry.clone()).unwrap();
    catalog.add_listing(entry).unwrap();

    assert_eq!(catalog.instrument_count(), 1);
    assert_eq!(catalog.listing_count(), 1);
}

#[test]
fn catalog_can_map_one_canonical_instrument_to_multiple_exchanges() {
    let id = identity("asset:bitcoin");
    let mut catalog = ListingCatalog::new();
    catalog.register_instrument(id.clone());
    catalog
        .add_listing(listing(&id, Exchange::Binance, "BTCUSDT"))
        .unwrap();
    catalog
        .add_listing(listing(&id, Exchange::Okx, "BTC-USDT"))
        .unwrap();

    assert_eq!(catalog.listings_for(&id).count(), 2);
}
