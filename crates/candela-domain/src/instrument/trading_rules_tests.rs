use super::*;
use crate::{
    instrument::{
        Asset, AssetId, CanonicalInstrument, ContractSize, ContractSizeError, InstrumentId,
        InstrumentKind, InstrumentListing, MarketCatalog, MarketCatalogError, MinimumNotional,
        MinimumQuantity, OrderQuantityUnit, PriceIncrement, QuantityIncrement, RulesRevision,
        Symbol, TradingRulesCatalogError, TradingRulesError, TradingStatus,
    },
    market::{AssetCode, Exchange, MarketProduct},
    market_data::{MarketTimestamp, Notional, NotionalError, Volume},
};

fn listing() -> InstrumentListing {
    InstrumentListing::new(
        InstrumentId::new("instrument:btc-usdt").unwrap(),
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Spot,
    )
}

fn snapshot(revision: u64, observed_at: i128) -> InstrumentTradingRules {
    InstrumentTradingRules::new(
        listing(),
        RulesRevision::new(revision).unwrap(),
        MarketTimestamp::from_unix_nanoseconds(observed_at).unwrap(),
        PriceIncrement::new("0.01".parse().unwrap()).unwrap(),
        QuantityIncrement::new("0.0001".parse().unwrap()).unwrap(),
        OrderQuantityUnit::BaseAsset,
        Some(MinimumQuantity::new("0.001".parse().unwrap())),
        Some(MinimumNotional::new(
            "5".parse().unwrap(),
            AssetCode::new("USDT").unwrap(),
        )),
        TradingStatus::Trading,
    )
    .unwrap()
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

#[test]
fn trading_rule_value_types_reject_invalid_increments_and_thresholds() {
    assert_eq!(RulesRevision::new(0), Err(TradingRulesError::ZeroRevision),);
    assert_eq!(
        PriceIncrement::new("0".parse().unwrap()),
        Err(TradingRulesError::NonPositivePriceIncrement),
    );
    assert_eq!(
        PriceIncrement::new("-0.01".parse().unwrap()),
        Err(TradingRulesError::NonPositivePriceIncrement),
    );
    assert_eq!(
        QuantityIncrement::new(Volume::zero()),
        Err(TradingRulesError::ZeroQuantityIncrement),
    );
    assert_eq!("-1".parse::<Notional>(), Err(NotionalError::Negative));
    assert_eq!(
        ContractSize::new(Volume::zero(), AssetCode::new("USD").unwrap()),
        Err(ContractSizeError::NonPositive),
    );
}

#[test]
fn catalog_retains_immutable_listing_scoped_rules_revisions() {
    let mut catalog = catalog_with_listing();
    let first = snapshot(1, 100);
    let second = snapshot(2, 200);

    assert_eq!(catalog.append_trading_rules(first.clone()), Ok(true));
    assert_eq!(catalog.append_trading_rules(first.clone()), Ok(false));
    assert_eq!(catalog.append_trading_rules(second.clone()), Ok(true));
    assert_eq!(catalog.current_trading_rules(&listing()), Some(&second));
    assert_eq!(catalog.trading_rules_history(&listing()).count(), 2);
    assert_eq!(catalog.trading_rules_listing_count(), 1);
    assert_eq!(catalog.trading_rules_snapshot_count(), 2);
    assert_eq!(
        catalog
            .current_trading_rules(&listing())
            .unwrap()
            .minimum_notional()
            .unwrap()
            .asset()
            .as_str(),
        "USDT"
    );
    assert_eq!(first.revision().get(), 1);
}

#[test]
fn catalog_rejects_revision_reuse_and_stale_snapshots_without_mutation() {
    let mut catalog = catalog_with_listing();
    catalog.append_trading_rules(snapshot(2, 200)).unwrap();

    let conflicting = InstrumentTradingRules::new(
        listing(),
        RulesRevision::new(2).unwrap(),
        MarketTimestamp::from_unix_nanoseconds(200).unwrap(),
        PriceIncrement::new("0.02".parse().unwrap()).unwrap(),
        QuantityIncrement::new("0.0001".parse().unwrap()).unwrap(),
        OrderQuantityUnit::BaseAsset,
        Some(MinimumQuantity::new("0.001".parse().unwrap())),
        None,
        TradingStatus::Suspended,
    )
    .unwrap();
    assert_eq!(
        catalog.append_trading_rules(conflicting),
        Err(MarketCatalogError::TradingRules(
            TradingRulesCatalogError::RevisionConflict(2)
        )),
    );
    assert_eq!(
        catalog.append_trading_rules(snapshot(1, 300)),
        Err(MarketCatalogError::TradingRules(
            TradingRulesCatalogError::StaleRevision {
                current: 2,
                incoming: 1,
            }
        )),
    );
    assert_eq!(catalog.trading_rules_snapshot_count(), 1);
}

#[test]
fn catalog_rejects_unknown_listings_and_observation_time_regression() {
    let mut catalog = catalog_with_listing();
    let unknown = InstrumentTradingRules::new(
        InstrumentListing::new(
            InstrumentId::new("instrument:btc-usdt").unwrap(),
            Exchange::Bybit,
            Symbol::new("BTCUSDT").unwrap(),
            MarketProduct::Spot,
        ),
        RulesRevision::new(1).unwrap(),
        MarketTimestamp::from_unix_nanoseconds(100).unwrap(),
        PriceIncrement::new("0.01".parse().unwrap()).unwrap(),
        QuantityIncrement::new("0.0001".parse().unwrap()).unwrap(),
        OrderQuantityUnit::BaseAsset,
        Some(MinimumQuantity::new("0.001".parse().unwrap())),
        None,
        TradingStatus::Unknown,
    )
    .unwrap();
    assert_eq!(
        catalog.append_trading_rules(unknown),
        Err(MarketCatalogError::TradingRules(
            TradingRulesCatalogError::UnknownListing
        )),
    );

    catalog.append_trading_rules(snapshot(1, 200)).unwrap();
    assert_eq!(
        catalog.append_trading_rules(snapshot(2, 100)),
        Err(MarketCatalogError::TradingRules(
            TradingRulesCatalogError::ObservationTimeRegression
        )),
    );
    assert_eq!(catalog.trading_rules_snapshot_count(), 1);
}

#[test]
fn quantity_unit_preserves_contract_count_and_explicit_contract_size() {
    let contract_size =
        ContractSize::new("100".parse().unwrap(), AssetCode::new("USD").unwrap()).unwrap();
    let listing = InstrumentListing::new(
        InstrumentId::new("instrument:btc-usd-inverse").unwrap(),
        Exchange::Binance,
        Symbol::new("BTCUSD_PERP").unwrap(),
        MarketProduct::Derivative(crate::market::DerivativeMarket::new(
            crate::market::ContractKind::Perpetual,
            crate::market::MarginModel::Inverse,
            AssetCode::new("BTC").unwrap(),
            AssetCode::new("BTC").unwrap(),
        )),
    );
    let unit = OrderQuantityUnit::Contracts(contract_size.clone());
    let rules = InstrumentTradingRules::new(
        listing,
        RulesRevision::new(1).unwrap(),
        MarketTimestamp::from_unix_nanoseconds(100).unwrap(),
        PriceIncrement::new("0.1".parse().unwrap()).unwrap(),
        QuantityIncrement::new("1".parse().unwrap()).unwrap(),
        unit.clone(),
        Some(MinimumQuantity::new("1".parse().unwrap())),
        None,
        TradingStatus::Trading,
    )
    .unwrap();

    assert_eq!(rules.quantity_unit(), &unit);
    let OrderQuantityUnit::Contracts(size) = rules.quantity_unit() else {
        panic!("expected contract-denominated quantity");
    };
    assert_eq!(size.amount().to_string(), "100");
    assert_eq!(size.asset().as_str(), "USD");
}

#[test]
fn spot_rules_reject_contract_denominated_order_quantity() {
    let unit = OrderQuantityUnit::Contracts(
        ContractSize::new("1".parse().unwrap(), AssetCode::new("BTC").unwrap()).unwrap(),
    );
    assert_eq!(
        InstrumentTradingRules::new(
            listing(),
            RulesRevision::new(1).unwrap(),
            MarketTimestamp::from_unix_nanoseconds(100).unwrap(),
            PriceIncrement::new("0.01".parse().unwrap()).unwrap(),
            QuantityIncrement::new("0.001".parse().unwrap()).unwrap(),
            unit,
            None,
            None,
            TradingStatus::Trading,
        ),
        Err(TradingRulesError::ContractQuantityForSpot),
    );
}
