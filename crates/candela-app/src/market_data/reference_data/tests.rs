use super::{CanonicalReferenceDataError, load_embedded_manifest, load_manifest};
use candela_domain::{
    instrument::{AssetId, ExchangeAssetReference, InstrumentId, MarketCatalogError},
    market::{ContractKind, Exchange},
};

const SOURCE: &str = "https://example.org/reference";
const REVIEWED_AT: &str = "2026-12-16T12:00:00Z";

fn provenance() -> serde_json::Value {
    serde_json::json!({"rationale":"Canonical identity reviewed against cited evidence.","reviewed_at":REVIEWED_AT,"sources":[{"uri":SOURCE,"description":"Official reference documentation."}]})
}

fn base_manifest() -> serde_json::Value {
    serde_json::json!({
        "schema_version":1,
        "assets":[
            {"id":"asset:bitcoin","code":"BTC","display_name":"Bitcoin","provenance":provenance()},
            {"id":"asset:usd","code":"USD","display_name":"US Dollar","provenance":provenance()},
            {"id":"asset:tether","code":"USDT","display_name":"Tether","provenance":provenance()}
        ],
        "exchange_asset_bindings":[{"exchange":"bybit","reference":"BTC","asset_id":"asset:bitcoin","provenance":provenance()}],
        "instruments":[
            {"id":"instrument:btc-usd-spot","kind":"spot","base_asset_id":"asset:bitcoin","quote_asset_id":"asset:usd","provenance":provenance()},
            {"id":"instrument:btc-usdt-perpetual","kind":"derivative","base_asset_id":"asset:bitcoin","quote_asset_id":"asset:tether","derivative":{"contract_kind":{"kind":"perpetual"},"margin_model":"linear","margin_asset_id":"asset:tether","settlement_asset_id":"asset:tether","contract_size":{"amount":"0.001","asset_id":"asset:bitcoin"}},"provenance":provenance()}
        ]
    })
}

#[test]
fn loads_spot_and_fully_specified_derivative_records_transactionally() {
    let loaded = load_manifest(&base_manifest().to_string()).unwrap();
    let catalog = loaded.catalog();
    assert_eq!(loaded.schema_version(), 1);
    assert_eq!(catalog.asset_count(), 3);
    assert_eq!(catalog.asset_reference_count(), 1);
    assert_eq!(catalog.instrument_count(), 2);
    assert_eq!(
        catalog
            .asset_id_for_reference(&ExchangeAssetReference::new(Exchange::Bybit, "BTC").unwrap())
            .unwrap()
            .as_str(),
        "asset:bitcoin"
    );
    assert!(
        catalog
            .spot_instrument_id(
                &AssetId::new("asset:bitcoin").unwrap(),
                &AssetId::new("asset:usd").unwrap()
            )
            .is_some()
    );
    let derivative = catalog
        .instrument(&InstrumentId::new("instrument:btc-usdt-perpetual").unwrap())
        .unwrap();
    assert_eq!(
        derivative
            .derivative_terms()
            .unwrap()
            .contract_size()
            .amount()
            .to_string(),
        "0.001"
    );
    let review = loaded
        .provenance("instrument:instrument:btc-usdt-perpetual")
        .unwrap();
    assert_eq!(review.sources().len(), 1);
    assert_eq!(review.reviewed_at(), REVIEWED_AT);
}

#[test]
fn embedded_manifest_loads_reviewed_bybit_inverse_market_references() {
    let loaded = load_embedded_manifest().unwrap();
    let catalog = loaded.catalog();
    assert_eq!(loaded.schema_version(), 1);
    assert_eq!(catalog.asset_count(), 3);
    assert_eq!(catalog.asset_reference_count(), 3);
    assert_eq!(catalog.instrument_count(), 2);

    for (reference, expected_asset) in [
        ("BTC", "asset:bitcoin"),
        ("ETH", "asset:ethereum"),
        ("USD", "asset:usd"),
    ] {
        let reference = ExchangeAssetReference::new(Exchange::Bybit, reference).unwrap();
        assert_eq!(
            catalog.asset_id_for_reference(&reference).unwrap().as_str(),
            expected_asset
        );
        assert!(
            loaded
                .provenance(&format!("binding:bybit:{}", reference.as_str()))
                .is_some()
        );
    }

    for (instrument_id, base, quote, underlying) in [
        (
            "instrument:btc-usd-1usd-inverse-perpetual",
            "asset:bitcoin",
            "asset:usd",
            "asset:bitcoin",
        ),
        (
            "instrument:eth-usd-1usd-inverse-perpetual",
            "asset:ethereum",
            "asset:usd",
            "asset:ethereum",
        ),
    ] {
        let instrument = catalog
            .instrument(&InstrumentId::new(instrument_id).unwrap())
            .unwrap();
        assert_eq!(instrument.base_asset().as_str(), base);
        assert_eq!(instrument.quote_asset().as_str(), quote);
        let terms = instrument.derivative_terms().unwrap();
        assert_eq!(
            terms.margin_model(),
            candela_domain::market::MarginModel::Inverse
        );
        assert_eq!(terms.margin_asset().as_str(), underlying);
        assert_eq!(terms.settlement_asset().as_str(), underlying);
        assert_eq!(terms.contract_size().amount().to_string(), "1");
        assert_eq!(terms.contract_size().asset().as_str(), "asset:usd");
        assert!(
            loaded
                .provenance(&format!("instrument:{}", instrument_id))
                .is_some()
        );
    }

    assert!(loaded.provenance("asset:asset:bitcoin").is_some());
    assert!(loaded.provenance("asset:asset:ethereum").is_some());
    assert!(loaded.provenance("asset:asset:usd").is_some());
    assert!(
        catalog
            .asset(&AssetId::new("asset:tether").unwrap())
            .is_none()
    );
}

#[test]
fn rejects_unknown_versions_and_unknown_fields() {
    let mut manifest = base_manifest();
    manifest["schema_version"] = serde_json::json!(2);
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::UnsupportedSchemaVersion(2))
    ));
    let mut manifest = base_manifest();
    manifest["unexpected"] = serde_json::json!(true);
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidManifest(_))
    ));
}

#[test]
fn rejects_duplicate_ids_and_exchange_bindings() {
    let mut manifest = base_manifest();
    let duplicate = manifest["assets"][0].clone();
    manifest["assets"].as_array_mut().unwrap().push(duplicate);
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidRecord { .. })
    ));
    let mut manifest = base_manifest();
    manifest["exchange_asset_bindings"].as_array_mut().unwrap().push(serde_json::json!({"exchange":"bybit","reference":"BTC","asset_id":"asset:usd","provenance":provenance()}));
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidRecord { .. })
    ));
}

#[test]
fn rejects_unknown_asset_references_and_incomplete_derivatives() {
    let mut manifest = base_manifest();
    manifest["exchange_asset_bindings"][0]["asset_id"] = serde_json::json!("asset:missing");
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::Catalog(
            MarketCatalogError::UnknownAssetReferenceTarget { .. }
        ))
    ));
    let mut manifest = base_manifest();
    manifest["instruments"][1]
        .as_object_mut()
        .unwrap()
        .remove("derivative");
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidRecord { .. })
    ));
}

#[test]
fn rejects_missing_or_invalid_provenance() {
    let mut manifest = base_manifest();
    manifest["assets"][0]
        .as_object_mut()
        .unwrap()
        .remove("provenance");
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidManifest(_))
    ));
    let mut manifest = base_manifest();
    manifest["assets"][0]["provenance"]["sources"] = serde_json::json!([]);
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidRecord { .. })
    ));
    let mut manifest = base_manifest();
    manifest["assets"][0]["provenance"]["reviewed_at"] = serde_json::json!("not-a-timestamp");
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidRecord { .. })
    ));
}

#[test]
fn rejects_spot_derivative_mismatch_and_canonical_identity_conflicts() {
    let mut manifest = base_manifest();
    manifest["instruments"][0]["derivative"] = manifest["instruments"][1]["derivative"].clone();
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidRecord { .. })
    ));
    let mut manifest = base_manifest();
    manifest["instruments"].as_array_mut().unwrap().push(serde_json::json!({"id":"instrument:btc-usd-spot-alias","kind":"spot","base_asset_id":"asset:bitcoin","quote_asset_id":"asset:usd","provenance":provenance()}));
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::Catalog(
            MarketCatalogError::SpotInstrumentIdentityConflict { .. }
        ))
    ));
}

#[test]
fn loads_complete_option_contract_identity_and_requires_all_top_level_sections() {
    let mut manifest = base_manifest();
    manifest["instruments"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id":"instrument:btc-usdt-call-option",
            "kind":"derivative",
            "base_asset_id":"asset:bitcoin",
            "quote_asset_id":"asset:tether",
            "derivative":{
                "contract_kind":{
                    "kind":"option",
                    "expiry":"2027-03-27T08:00:00Z",
                    "strike":"100000",
                    "option_type":"call",
                    "exercise_style":"european",
                    "settlement_style":"cash_settled"
                },
                "margin_model":"linear",
                "margin_asset_id":"asset:tether",
                "settlement_asset_id":"asset:tether",
                "contract_size":{"amount":"1","asset_id":"asset:bitcoin"}
            },
            "provenance":provenance()
        }));
    let loaded = load_manifest(&manifest.to_string()).unwrap();
    let option = loaded
        .catalog()
        .instrument(&InstrumentId::new("instrument:btc-usdt-call-option").unwrap())
        .unwrap();
    assert!(matches!(
        option.derivative_terms().unwrap().contract_kind(),
        ContractKind::Option { .. }
    ));

    let mut manifest = base_manifest();
    manifest.as_object_mut().unwrap().remove("assets");
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidManifest(_))
    ));
}

#[test]
fn rejects_provenance_sources_without_a_valid_http_authority() {
    let mut manifest = base_manifest();
    manifest["assets"][0]["provenance"]["sources"][0]["uri"] = serde_json::json!("https://");
    assert!(matches!(
        load_manifest(&manifest.to_string()),
        Err(CanonicalReferenceDataError::InvalidRecord { .. })
    ));
}
