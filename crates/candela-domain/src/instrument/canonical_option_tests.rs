use super::*;
use crate::market::{
    AssetCode, ContractKind, DerivativeOptionType, MarginModel, OptionContractTerms,
    OptionExerciseStyle, OptionSettlementStyle, StrikePrice,
};
use crate::market_data::{MarketTimestamp, Price, Volume};

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}

#[test]
fn derivative_identity_distinguishes_option_strike_direction_expiry_and_conventions() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:tether", "USDT", "Tether"))
        .unwrap();

    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    let expiry = "2027-03-27T08:00:00Z".parse::<MarketTimestamp>().unwrap();
    let later_expiry = "2027-03-28T08:00:00Z".parse::<MarketTimestamp>().unwrap();

    let make_terms = |expiry, strike: &str, option_type, exercise_style, settlement_style| {
        let option = OptionContractTerms::new(
            expiry,
            StrikePrice::new(strike.parse::<Price>().unwrap()).unwrap(),
            option_type,
            exercise_style,
            settlement_style,
        );
        CanonicalDerivativeTerms::new(
            ContractKind::Option { terms: option },
            MarginModel::Linear,
            usdt.clone(),
            usdt.clone(),
            CanonicalContractSize::new("1".parse::<Volume>().unwrap(), btc.clone()).unwrap(),
        )
    };

    let definitions = [
        (
            "instrument:btc-usdt-27mar27-70000-call",
            make_terms(
                expiry,
                "70000",
                DerivativeOptionType::Call,
                OptionExerciseStyle::European,
                OptionSettlementStyle::CashSettled,
            ),
        ),
        (
            "instrument:btc-usdt-27mar27-70000-put",
            make_terms(
                expiry,
                "70000",
                DerivativeOptionType::Put,
                OptionExerciseStyle::European,
                OptionSettlementStyle::CashSettled,
            ),
        ),
        (
            "instrument:btc-usdt-27mar27-71000-call",
            make_terms(
                expiry,
                "71000",
                DerivativeOptionType::Call,
                OptionExerciseStyle::European,
                OptionSettlementStyle::CashSettled,
            ),
        ),
        (
            "instrument:btc-usdt-28mar27-70000-call",
            make_terms(
                later_expiry,
                "70000",
                DerivativeOptionType::Call,
                OptionExerciseStyle::European,
                OptionSettlementStyle::CashSettled,
            ),
        ),
        (
            "instrument:btc-usdt-27mar27-70000-american-call",
            make_terms(
                expiry,
                "70000",
                DerivativeOptionType::Call,
                OptionExerciseStyle::American,
                OptionSettlementStyle::CashSettled,
            ),
        ),
        (
            "instrument:btc-usdt-27mar27-70000-physical-call",
            make_terms(
                expiry,
                "70000",
                DerivativeOptionType::Call,
                OptionExerciseStyle::European,
                OptionSettlementStyle::PhysicalDelivery,
            ),
        ),
    ];

    for (raw_id, terms) in definitions {
        let id = InstrumentId::new(raw_id).unwrap();
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                id.clone(),
                btc.clone(),
                usdt.clone(),
                terms.clone(),
            ))
            .unwrap();
        assert_eq!(
            catalog.derivative_instrument_id(&btc, &usdt, &terms),
            Some(&id)
        );
    }

    assert_eq!(catalog.instrument_count(), 6);
}
