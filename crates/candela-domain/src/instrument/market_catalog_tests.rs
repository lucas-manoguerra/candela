use super::*;
use crate::market::{AssetCode, Exchange, MarketProduct};

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

fn instrument(kind: InstrumentKind) -> CanonicalInstrument {
    CanonicalInstrument::new(
        InstrumentId::new("instrument:btc-usdt").unwrap(),
        kind,
        AssetId::new("asset:btc").unwrap(),
        AssetId::new("asset:usdt").unwrap(),
    )
}

#[test]
fn asset_registration_is_idempotent_and_allows_duplicate_tickers() {
    let mut catalog = MarketCatalog::new();
    let btc = asset("asset:btc", "BTC", "Bitcoin");
    assert_eq!(catalog.register_asset(btc.clone()), Ok(true));
    assert_eq!(catalog.register_asset(btc), Ok(false));
    assert_eq!(
        catalog.register_asset(asset("asset:wrapped-btc", "BTC", "Wrapped Bitcoin")),
        Ok(true)
    );
    assert_eq!(catalog.asset_count(), 2);
}

#[test]
fn conflicting_asset_metadata_is_rejected_without_mutation() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:btc", "BTC", "Bitcoin"))
        .unwrap();
    assert_eq!(
        catalog.register_asset(asset("asset:btc", "XBT", "Bitcoin")),
        Err(MarketCatalogError::AssetConflict(
            AssetId::new("asset:btc").unwrap()
        ))
    );
    assert_eq!(catalog.asset_count(), 1);
}

#[test]
fn instrument_requires_registered_assets_and_exact_replay_is_idempotent() {
    let mut catalog = MarketCatalog::new();
    assert!(matches!(
        catalog.register_instrument(instrument(InstrumentKind::Spot)),
        Err(MarketCatalogError::UnknownAsset { .. })
    ));
    catalog
        .register_asset(asset("asset:btc", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:usdt", "USDT", "Tether"))
        .unwrap();
    assert_eq!(
        catalog.register_instrument(instrument(InstrumentKind::Spot)),
        Ok(true)
    );
    assert_eq!(
        catalog.register_instrument(instrument(InstrumentKind::Spot)),
        Ok(false)
    );
    assert_eq!(catalog.instrument_count(), 1);
}

#[test]
fn market_catalog_iterates_over_all_listings_in_deterministic_order() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:btc", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:usdt", "USDT", "Tether"))
        .unwrap();
    catalog
        .register_instrument(instrument(InstrumentKind::Spot))
        .unwrap();

    let instrument_id = InstrumentId::new("instrument:btc-usdt").unwrap();
    let binance = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Spot,
    );
    let okx = InstrumentListing::new(
        instrument_id.clone(),
        Exchange::Okx,
        Symbol::new("BTC-USDT").unwrap(),
        MarketProduct::Spot,
    );
    catalog.add_listing(okx.clone()).unwrap();
    catalog.add_listing(binance.clone()).unwrap();

    assert_eq!(
        catalog.listings().cloned().collect::<Vec<_>>(),
        vec![binance, okx]
    );
    assert_eq!(catalog.listings_for(&instrument_id).count(), 2);
}

#[test]
fn listing_product_must_match_canonical_instrument_kind() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:btc", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:usdt", "USDT", "Tether"))
        .unwrap();
    catalog
        .register_instrument(instrument(InstrumentKind::Spot))
        .unwrap();
    let listing = InstrumentListing::new(
        InstrumentId::new("instrument:btc-usdt").unwrap(),
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Derivative(crate::market::DerivativeMarket::new(
            crate::market::ContractKind::Perpetual,
            crate::market::MarginModel::Linear,
            AssetCode::new("USDT").unwrap(),
            AssetCode::new("USDT").unwrap(),
        )),
    );
    assert!(matches!(
        catalog.add_listing(listing),
        Err(MarketCatalogError::ProductKindMismatch(_))
    ));
    assert_eq!(catalog.listing_count(), 0);
}

#[test]
fn exchange_asset_references_require_explicit_registered_targets_and_are_idempotent() {
    let mut catalog = MarketCatalog::new();
    let btc = AssetId::new("asset:bitcoin").unwrap();
    let binance_btc = ExchangeAssetReference::new(Exchange::Binance, "BTC").unwrap();

    assert!(matches!(
        catalog.bind_asset_reference(binance_btc.clone(), btc.clone()),
        Err(MarketCatalogError::UnknownAssetReferenceTarget { .. })
    ));
    assert_eq!(catalog.asset_reference_count(), 0);

    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    assert_eq!(
        catalog.bind_asset_reference(binance_btc.clone(), btc.clone()),
        Ok(true)
    );
    assert_eq!(
        catalog.bind_asset_reference(binance_btc.clone(), btc.clone()),
        Ok(false)
    );
    assert_eq!(catalog.asset_id_for_reference(&binance_btc), Some(&btc));
    assert_eq!(catalog.asset_reference_count(), 1);
}

#[test]
fn exchange_asset_references_are_exchange_scoped_and_conflicts_do_not_mutate() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:wrapped-bitcoin", "BTC", "Wrapped Bitcoin"))
        .unwrap();

    let binance_btc = ExchangeAssetReference::new(Exchange::Binance, "BTC").unwrap();
    let okx_btc = ExchangeAssetReference::new(Exchange::Okx, "BTC").unwrap();
    let bitcoin = AssetId::new("asset:bitcoin").unwrap();
    let wrapped = AssetId::new("asset:wrapped-bitcoin").unwrap();

    assert_eq!(
        catalog.bind_asset_reference(binance_btc.clone(), bitcoin.clone()),
        Ok(true)
    );
    assert_eq!(
        catalog.bind_asset_reference(okx_btc.clone(), wrapped.clone()),
        Ok(true)
    );
    assert_eq!(catalog.asset_id_for_reference(&binance_btc), Some(&bitcoin));
    assert_eq!(catalog.asset_id_for_reference(&okx_btc), Some(&wrapped));
    assert!(matches!(
        catalog.bind_asset_reference(binance_btc.clone(), wrapped),
        Err(MarketCatalogError::AssetReferenceConflict { .. })
    ));
    assert_eq!(catalog.asset_id_for_reference(&binance_btc), Some(&bitcoin));
    assert_eq!(catalog.asset_reference_count(), 2);
}

#[test]
fn spot_instrument_identity_resolves_by_ordered_canonical_asset_pair() {
    let mut catalog = MarketCatalog::new();
    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:tether", "USDT", "Tether"))
        .unwrap();

    let id = InstrumentId::new("instrument:bitcoin-tether-spot").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            id.clone(),
            InstrumentKind::Spot,
            btc.clone(),
            usdt.clone(),
        ))
        .unwrap();

    assert_eq!(catalog.spot_instrument_id(&btc, &usdt), Some(&id));
    assert_eq!(catalog.spot_instrument_id(&usdt, &btc), None);
    assert_eq!(catalog.spot_instrument_id(&btc, &btc), None);

    let binance_listing = InstrumentListing::new(
        id.clone(),
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Spot,
    );
    let okx_listing = InstrumentListing::new(
        id.clone(),
        Exchange::Okx,
        Symbol::new("BTC-USDT").unwrap(),
        MarketProduct::Spot,
    );
    catalog.add_listing(binance_listing.clone()).unwrap();
    catalog.add_listing(okx_listing.clone()).unwrap();
    assert_eq!(
        catalog.find_listing(
            Exchange::Binance,
            binance_listing.symbol(),
            binance_listing.product()
        ),
        Some(&binance_listing),
    );
    assert_eq!(
        catalog.find_listing(Exchange::Okx, okx_listing.symbol(), okx_listing.product()),
        Some(&okx_listing),
    );
}

#[test]
fn duplicate_spot_pair_cannot_be_assigned_a_second_canonical_id() {
    let mut catalog = MarketCatalog::new();
    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:tether", "USDT", "Tether"))
        .unwrap();

    let existing = InstrumentId::new("instrument:bitcoin-tether-spot").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            existing.clone(),
            InstrumentKind::Spot,
            btc.clone(),
            usdt.clone(),
        ))
        .unwrap();

    let conflicting = InstrumentId::new("instrument:btc-usdt-spot-alt").unwrap();
    assert_eq!(
        catalog.register_instrument(CanonicalInstrument::new(
            conflicting,
            InstrumentKind::Spot,
            btc.clone(),
            usdt.clone(),
        )),
        Err(MarketCatalogError::SpotInstrumentIdentityConflict {
            base_asset: btc.clone(),
            quote_asset: usdt.clone(),
            existing: existing.clone(),
        })
    );
    assert_eq!(catalog.instrument_count(), 1);
    assert_eq!(catalog.spot_instrument_id(&btc, &usdt), Some(&existing));
}

#[test]
fn spot_and_derivative_with_same_assets_have_distinct_identity_domains() {
    let mut catalog = MarketCatalog::new();
    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:tether", "USDT", "Tether"))
        .unwrap();

    let spot_id = InstrumentId::new("instrument:bitcoin-tether-spot").unwrap();
    let derivative_id = InstrumentId::new("instrument:bitcoin-tether-perpetual").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            spot_id.clone(),
            InstrumentKind::Spot,
            btc.clone(),
            usdt.clone(),
        ))
        .unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            derivative_id,
            InstrumentKind::Derivative,
            btc.clone(),
            usdt.clone(),
        ))
        .unwrap();

    assert_eq!(catalog.spot_instrument_id(&btc, &usdt), Some(&spot_id));
    assert_eq!(catalog.instrument_count(), 2);
}
