use candela_domain::{
    instrument::{InstrumentId, InstrumentListing, Symbol},
    market::{AssetCode, ContractKind, DerivativeMarket, Exchange, MarginModel, MarketProduct},
};

fn instrument_id() -> InstrumentId {
    InstrumentId::new("asset:bitcoin").unwrap()
}

#[test]
fn listings_preserve_canonical_identity_and_exchange_specific_symbols() {
    let identity = instrument_id();
    let listings = [
        InstrumentListing::new(
            identity.clone(),
            Exchange::Binance,
            Symbol::new("BTCUSDT").unwrap(),
            MarketProduct::Spot,
        ),
        InstrumentListing::new(
            identity.clone(),
            Exchange::Binance,
            Symbol::new("BTCUSDT").unwrap(),
            MarketProduct::Derivative(DerivativeMarket::new(
                ContractKind::Perpetual,
                MarginModel::Linear,
                AssetCode::new("USDT").unwrap(),
                AssetCode::new("USDT").unwrap(),
            )),
        ),
        InstrumentListing::new(
            identity.clone(),
            Exchange::Okx,
            Symbol::new("BTC-USDT").unwrap(),
            MarketProduct::Spot,
        ),
    ];

    assert!(
        listings
            .iter()
            .all(|listing| listing.instrument_id() == &identity)
    );
    assert_eq!(listings[0].exchange(), Exchange::Binance);
    assert_eq!(listings[0].symbol().as_str(), "BTCUSDT");
    assert_eq!(
        listings[1].product(),
        &MarketProduct::Derivative(DerivativeMarket::new(
            ContractKind::Perpetual,
            MarginModel::Linear,
            AssetCode::new("USDT").unwrap(),
            AssetCode::new("USDT").unwrap(),
        ))
    );
    assert_eq!(listings[2].exchange(), Exchange::Okx);
    assert_eq!(listings[2].symbol().as_str(), "BTC-USDT");
}

#[test]
fn spot_and_derivative_listings_with_same_exchange_symbol_are_distinct() {
    let identity = instrument_id();
    let spot = InstrumentListing::new(
        identity.clone(),
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Spot,
    );
    let perpetual = InstrumentListing::new(
        identity,
        Exchange::Binance,
        Symbol::new("BTCUSDT").unwrap(),
        MarketProduct::Derivative(DerivativeMarket::new(
            ContractKind::Perpetual,
            MarginModel::Linear,
            AssetCode::new("USDT").unwrap(),
            AssetCode::new("USDT").unwrap(),
        )),
    );

    assert_ne!(spot, perpetual);
}

#[test]
fn listings_can_represent_inverse_and_dated_derivatives() {
    let expiry = "2026-12-25T08:00:00Z".parse().unwrap();
    let listing = InstrumentListing::new(
        instrument_id(),
        Exchange::Bybit,
        Symbol::new("BTCUSD-25DEC26").unwrap(),
        MarketProduct::Derivative(DerivativeMarket::new(
            ContractKind::DatedFuture { expiry },
            MarginModel::Inverse,
            AssetCode::new("BTC").unwrap(),
            AssetCode::new("BTC").unwrap(),
        )),
    );

    let MarketProduct::Derivative(derivative) = listing.product() else {
        panic!("expected derivative listing");
    };
    assert_eq!(derivative.contract_kind().expiry(), Some(expiry));
    assert_eq!(derivative.margin_model(), MarginModel::Inverse);
}

#[test]
fn listings_can_represent_options_with_complete_exercise_terms() {
    use candela_domain::{
        market::{
            DerivativeOptionType, OptionContractTerms, OptionExerciseStyle, OptionSettlementStyle,
            StrikePrice,
        },
        market_data::Price,
    };

    let expiry = "2027-03-27T08:00:00Z".parse().unwrap();
    let terms = OptionContractTerms::new(
        expiry,
        StrikePrice::new("70000".parse::<Price>().unwrap()).unwrap(),
        DerivativeOptionType::Call,
        OptionExerciseStyle::European,
        OptionSettlementStyle::CashSettled,
    );
    let listing = InstrumentListing::new(
        instrument_id(),
        Exchange::Bybit,
        Symbol::new("BTC-27MAR27-70000-C-USDT").unwrap(),
        MarketProduct::Derivative(DerivativeMarket::new(
            ContractKind::Option { terms },
            MarginModel::Linear,
            AssetCode::new("USDT").unwrap(),
            AssetCode::new("USDT").unwrap(),
        )),
    );

    let MarketProduct::Derivative(derivative) = listing.product() else {
        panic!("expected derivative option listing");
    };
    assert_eq!(derivative.contract_kind().expiry(), Some(expiry));
    assert_eq!(derivative.contract_kind().option_terms(), Some(&terms));
}
