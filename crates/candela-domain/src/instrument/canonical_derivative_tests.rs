use super::*;
use crate::market::{AssetCode, ContractKind, MarginModel};
use crate::market_data::Volume;

fn asset(id: &str, code: &str, name: &str) -> Asset {
    Asset::new(
        AssetId::new(id).unwrap(),
        AssetCode::new(code).unwrap(),
        name,
    )
    .unwrap()
}
fn derivative_terms(
    kind: ContractKind,
    model: MarginModel,
    margin_asset: &str,
    settlement_asset: &str,
    contract_amount: &str,
    contract_asset: &str,
) -> CanonicalDerivativeTerms {
    CanonicalDerivativeTerms::new(
        kind,
        model,
        AssetId::new(margin_asset).unwrap(),
        AssetId::new(settlement_asset).unwrap(),
        CanonicalContractSize::new(
            contract_amount.parse::<Volume>().unwrap(),
            AssetId::new(contract_asset).unwrap(),
        )
        .unwrap(),
    )
}

#[test]
fn derivative_instrument_identity_resolves_complete_stable_contract_terms() {
    let mut catalog = MarketCatalog::new();
    for (id, code, name) in [
        ("asset:bitcoin", "BTC", "Bitcoin"),
        ("asset:tether", "USDT", "Tether"),
        ("asset:usd", "USD", "US Dollar"),
    ] {
        catalog.register_asset(asset(id, code, name)).unwrap();
    }

    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    let terms = derivative_terms(
        ContractKind::Perpetual,
        MarginModel::Linear,
        "asset:tether",
        "asset:tether",
        "0.001",
        "asset:bitcoin",
    );
    let id = InstrumentId::new("instrument:btc-usdt-linear-perpetual").unwrap();
    let instrument =
        CanonicalInstrument::new_derivative(id.clone(), btc.clone(), usdt.clone(), terms.clone());

    assert_eq!(catalog.register_instrument(instrument.clone()), Ok(true));
    assert_eq!(catalog.register_instrument(instrument), Ok(false));
    assert_eq!(
        catalog.derivative_instrument_id(&btc, &usdt, &terms),
        Some(&id)
    );

    let conflicting_id = InstrumentId::new("instrument:btc-usdt-perpetual-duplicate").unwrap();
    assert_eq!(
        catalog.register_instrument(CanonicalInstrument::new_derivative(
            conflicting_id,
            btc.clone(),
            usdt.clone(),
            terms.clone(),
        )),
        Err(MarketCatalogError::DerivativeInstrumentIdentityConflict {
            existing: id.clone(),
        })
    );
    assert_eq!(catalog.instrument_count(), 1);
    assert_eq!(
        catalog.derivative_instrument_id(&btc, &usdt, &terms),
        Some(&id)
    );
}

#[test]
fn derivative_identity_distinguishes_expiry_margin_model_and_contract_denomination() {
    let mut catalog = MarketCatalog::new();
    for (id, code, name) in [
        ("asset:bitcoin", "BTC", "Bitcoin"),
        ("asset:tether", "USDT", "Tether"),
        ("asset:usd", "USD", "US Dollar"),
    ] {
        catalog.register_asset(asset(id, code, name)).unwrap();
    }

    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    let perpetual = derivative_terms(
        ContractKind::Perpetual,
        MarginModel::Linear,
        "asset:tether",
        "asset:tether",
        "0.001",
        "asset:bitcoin",
    );
    let dated_inverse = derivative_terms(
        ContractKind::DatedFuture {
            expiry: "2027-03-26T08:00:00Z".parse().unwrap(),
        },
        MarginModel::Inverse,
        "asset:bitcoin",
        "asset:bitcoin",
        "100",
        "asset:usd",
    );
    let perpetual_id = InstrumentId::new("instrument:btc-usdt-perpetual").unwrap();
    let dated_id = InstrumentId::new("instrument:btc-usdt-dated-inverse").unwrap();

    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            perpetual_id.clone(),
            btc.clone(),
            usdt.clone(),
            perpetual.clone(),
        ))
        .unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            dated_id.clone(),
            btc.clone(),
            usdt.clone(),
            dated_inverse.clone(),
        ))
        .unwrap();

    assert_eq!(
        catalog.derivative_instrument_id(&btc, &usdt, &perpetual),
        Some(&perpetual_id)
    );
    assert_eq!(
        catalog.derivative_instrument_id(&btc, &usdt, &dated_inverse),
        Some(&dated_id)
    );
}

#[test]
fn derivative_identity_uses_asset_ids_even_when_tickers_are_equal() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:tether", "USDT", "Tether"))
        .unwrap();
    catalog
        .register_asset(asset("asset:wrapped-tether", "USDT", "Wrapped Tether"))
        .unwrap();

    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    let wrapped_usdt = AssetId::new("asset:wrapped-tether").unwrap();
    let standard_terms = derivative_terms(
        ContractKind::Perpetual,
        MarginModel::Linear,
        "asset:tether",
        "asset:tether",
        "0.001",
        "asset:bitcoin",
    );
    let wrapped_terms = derivative_terms(
        ContractKind::Perpetual,
        MarginModel::Linear,
        "asset:wrapped-tether",
        "asset:wrapped-tether",
        "0.001",
        "asset:bitcoin",
    );
    let standard_id = InstrumentId::new("instrument:btc-usdt-perpetual").unwrap();
    let wrapped_id = InstrumentId::new("instrument:btc-wusdt-perpetual").unwrap();

    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            standard_id.clone(),
            btc.clone(),
            usdt.clone(),
            standard_terms.clone(),
        ))
        .unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new_derivative(
            wrapped_id.clone(),
            btc.clone(),
            usdt.clone(),
            wrapped_terms.clone(),
        ))
        .unwrap();

    assert_eq!(
        catalog.derivative_instrument_id(&btc, &usdt, &standard_terms),
        Some(&standard_id)
    );
    assert_eq!(
        catalog.derivative_instrument_id(&btc, &usdt, &wrapped_terms),
        Some(&wrapped_id)
    );
    assert_ne!(usdt, wrapped_usdt);
}

#[test]
fn derivative_registration_requires_all_contract_assets_to_be_registered() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:tether", "USDT", "Tether"))
        .unwrap();

    let terms = derivative_terms(
        ContractKind::Perpetual,
        MarginModel::Linear,
        "asset:unknown-margin",
        "asset:tether",
        "0.001",
        "asset:bitcoin",
    );
    let id = InstrumentId::new("instrument:btc-usdt-invalid-margin").unwrap();

    assert_eq!(
        catalog.register_instrument(CanonicalInstrument::new_derivative(
            id.clone(),
            AssetId::new("asset:bitcoin").unwrap(),
            AssetId::new("asset:tether").unwrap(),
            terms,
        )),
        Err(MarketCatalogError::UnknownAsset {
            instrument_id: id,
            asset_id: AssetId::new("asset:unknown-margin").unwrap(),
        })
    );
    assert_eq!(catalog.instrument_count(), 0);
}

#[test]
fn derivative_identity_key_distinguishes_each_economic_term_independently() {
    let mut catalog = MarketCatalog::new();
    for (id, code, name) in [
        ("asset:bitcoin", "BTC", "Bitcoin"),
        ("asset:tether", "USDT", "Tether"),
        ("asset:usd", "USD", "US Dollar"),
    ] {
        catalog.register_asset(asset(id, code, name)).unwrap();
    }

    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    let dated = ContractKind::DatedFuture {
        expiry: "2027-03-26T08:00:00Z".parse().unwrap(),
    };
    let cases = [
        derivative_terms(
            ContractKind::Perpetual,
            MarginModel::Linear,
            "asset:tether",
            "asset:tether",
            "0.001",
            "asset:bitcoin",
        ),
        derivative_terms(
            dated,
            MarginModel::Linear,
            "asset:tether",
            "asset:tether",
            "0.001",
            "asset:bitcoin",
        ),
        derivative_terms(
            ContractKind::Perpetual,
            MarginModel::Inverse,
            "asset:tether",
            "asset:tether",
            "0.001",
            "asset:bitcoin",
        ),
        derivative_terms(
            ContractKind::Perpetual,
            MarginModel::Linear,
            "asset:usd",
            "asset:tether",
            "0.001",
            "asset:bitcoin",
        ),
        derivative_terms(
            ContractKind::Perpetual,
            MarginModel::Linear,
            "asset:tether",
            "asset:usd",
            "0.001",
            "asset:bitcoin",
        ),
        derivative_terms(
            ContractKind::Perpetual,
            MarginModel::Linear,
            "asset:tether",
            "asset:tether",
            "0.002",
            "asset:bitcoin",
        ),
        derivative_terms(
            ContractKind::Perpetual,
            MarginModel::Linear,
            "asset:tether",
            "asset:tether",
            "100",
            "asset:usd",
        ),
    ];

    for (index, terms) in cases.iter().enumerate() {
        let id = InstrumentId::new(format!("instrument:btc-usdt-derivative-{index}")).unwrap();
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                id.clone(),
                btc.clone(),
                usdt.clone(),
                terms.clone(),
            ))
            .unwrap();
        assert_eq!(
            catalog.derivative_instrument_id(&btc, &usdt, terms),
            Some(&id)
        );
    }
    assert_eq!(catalog.instrument_count(), cases.len());
}

#[test]
fn canonical_contract_size_rejects_zero() {
    assert_eq!(
        CanonicalContractSize::new(Volume::zero(), AssetId::new("asset:bitcoin").unwrap(),),
        Err(CanonicalContractSizeError::NonPositive)
    );
}

#[test]
fn incomplete_legacy_derivative_metadata_is_not_indexed_for_resolution() {
    let mut catalog = MarketCatalog::new();
    catalog
        .register_asset(asset("asset:bitcoin", "BTC", "Bitcoin"))
        .unwrap();
    catalog
        .register_asset(asset("asset:tether", "USDT", "Tether"))
        .unwrap();

    let btc = AssetId::new("asset:bitcoin").unwrap();
    let usdt = AssetId::new("asset:tether").unwrap();
    catalog
        .register_instrument(CanonicalInstrument::new(
            InstrumentId::new("instrument:legacy-btc-usdt-perpetual").unwrap(),
            InstrumentKind::Derivative,
            btc.clone(),
            usdt.clone(),
        ))
        .unwrap();

    let complete_terms = derivative_terms(
        ContractKind::Perpetual,
        MarginModel::Linear,
        "asset:tether",
        "asset:tether",
        "0.001",
        "asset:bitcoin",
    );
    assert_eq!(
        catalog.derivative_instrument_id(&btc, &usdt, &complete_terms),
        None
    );
}
