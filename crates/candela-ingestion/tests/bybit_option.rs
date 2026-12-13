use std::str::FromStr;

use candela_domain::{
    instrument::{OrderQuantityUnit, PriceIncrement, QuantityIncrement, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Price, Volume},
};
use candela_ingestion::providers::bybit::option::{
    BybitOptionInstruments, BybitOptionParseError, BybitOptionType,
};

const RESPONSE: &str = include_str!("fixtures/bybit_option_instruments.json");

#[test]
fn parses_option_pages_in_provider_order_and_preserves_cursor() {
    let response = BybitOptionInstruments::parse(RESPONSE).unwrap();
    assert_eq!(response.instruments().len(), 2);
    assert_eq!(
        response.instruments()[0].symbol().as_str(),
        "BTC-27MAR27-70000-P-USDT"
    );
    assert_eq!(
        response.instruments()[1].symbol().as_str(),
        "ETH-27MAR27-4000-C-USDT"
    );
    assert_eq!(
        response.next_page_cursor(),
        "first%3DETH-27MAR27-4000-C-USDT%26last%3DETH-27MAR27-4000-C-USDT"
    );
}

#[test]
fn extracts_strike_only_from_recognized_symbol_segments_and_checks_option_type() {
    let response = BybitOptionInstruments::parse(RESPONSE).unwrap();
    let put = &response.instruments()[0];
    assert_eq!(put.option_type(), BybitOptionType::Put);
    assert_eq!(put.provider_options_type(), "Put");
    assert_eq!(put.strike_price(), Some(Price::from_str("70000").unwrap()));

    let call = &response.instruments()[1];
    assert_eq!(call.option_type(), BybitOptionType::Call);
    assert_eq!(call.strike_price(), Some(Price::from_str("4000").unwrap()));

    let legacy_symbol = RESPONSE.replace("BTC-27MAR27-70000-P-USDT", "BTCUSDT-27MAR27-70000-P");
    let legacy = BybitOptionInstruments::parse(&legacy_symbol).unwrap();
    assert_eq!(
        legacy.instruments()[0].strike_price(),
        Some(Price::from_str("70000").unwrap())
    );

    let mismatch = RESPONSE.replace("BTC-27MAR27-70000-P-USDT", "BTC-27MAR27-70000-C-USDT");
    assert!(matches!(
        BybitOptionInstruments::parse(&mismatch),
        Err(BybitOptionParseError::InvalidValue {
            field: "symbol",
            ..
        })
    ));
}

#[test]
fn preserves_exact_expiry_settlement_and_fee_metadata() {
    let response = BybitOptionInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    let expiry = MarketTimestamp::from_unix_nanoseconds(1_806_134_400_000_000_000).unwrap();
    assert_eq!(btc.symbol_id(), Some(1001));
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USDT");
    assert_eq!(
        btc.settlement_asset(),
        Some(&AssetCode::new("USDT").unwrap())
    );
    assert_eq!(btc.provider_delivery_time(), "1806134400000");
    assert_eq!(btc.expiry(), expiry);
    assert_eq!(
        btc.launch_time(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_770_000_000_000_000_000).unwrap())
    );
    assert_eq!(
        btc.delivery_fee_rate(),
        Some(Price::from_str("0.00015").unwrap())
    );
    assert_eq!(btc.display_name(), Some("BTCUSDT-27MAR27-70000-P"));
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.provider_status(), "Trading");
}

#[test]
fn models_option_order_quantity_in_base_asset_units() {
    let response = BybitOptionInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    assert_eq!(btc.order_quantity_unit(), &OrderQuantityUnit::BaseAsset);

    let lot = btc.lot_size_filter().unwrap();
    assert_eq!(
        lot.minimum_quantity.value(),
        Volume::from_str("0.01").unwrap()
    );
    assert_eq!(
        lot.maximum_order_quantity,
        Some(Volume::from_str("500").unwrap())
    );
    assert_eq!(
        lot.quantity_step,
        QuantityIncrement::new(Volume::from_str("0.01").unwrap()).unwrap()
    );
    assert_eq!(lot.maximum_market_order_quantity, None);
    assert_eq!(lot.minimum_notional, None);
}

#[test]
fn preserves_exact_option_price_constraints_and_prelaunch_state() {
    let response = BybitOptionInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    let price = btc.price_filter().unwrap();
    assert_eq!(price.minimum, Some(Price::from_str("0.1").unwrap()));
    assert_eq!(price.maximum, Some(Price::from_str("50000").unwrap()));
    assert_eq!(
        price.tick_size,
        PriceIncrement::new(Price::from_str("0.1").unwrap()).unwrap()
    );

    let eth = &response.instruments()[1];
    assert_eq!(eth.symbol_id(), None);
    assert_eq!(eth.status(), TradingStatus::PreLaunch);
    assert_eq!(eth.option_type(), BybitOptionType::Call);
    assert_eq!(eth.strike_price(), Some(Price::from_str("4000").unwrap()));
    assert_eq!(eth.order_quantity_unit(), &OrderQuantityUnit::BaseAsset);
}

#[test]
fn preserves_unknown_option_type_and_unrecognized_symbol_format() {
    let unknown_type = RESPONSE.replace("\"optionsType\": \"Put\"", "\"optionsType\": \"Barrier\"");
    let response = BybitOptionInstruments::parse(&unknown_type).unwrap();
    assert_eq!(
        response.instruments()[0].option_type(),
        BybitOptionType::Unknown
    );
    assert_eq!(response.instruments()[0].provider_options_type(), "Barrier");
    assert_eq!(
        response.instruments()[0].strike_price(),
        Some(Price::from_str("70000").unwrap())
    );

    let unknown_symbol = RESPONSE.replace("BTC-27MAR27-70000-P-USDT", "BTCOPTIONTRADE");
    let response = BybitOptionInstruments::parse(&unknown_symbol).unwrap();
    assert_eq!(response.instruments()[0].strike_price(), None);
}

#[test]
fn rejects_api_errors_wrong_category_duplicate_identity_and_invalid_metadata() {
    let api_error = r#"{"retCode":10001,"retMsg":"failed","result":{"category":"option","list":[],"nextPageCursor":""}}"#;
    assert!(matches!(
        BybitOptionInstruments::parse(api_error),
        Err(BybitOptionParseError::ApiError { code, .. }) if code == "10001"
    ));

    let wrong_category = RESPONSE.replace("\"category\": \"option\"", "\"category\": \"inverse\"");
    assert!(matches!(
        BybitOptionInstruments::parse(&wrong_category),
        Err(BybitOptionParseError::InvalidValue {
            field: "result.category",
            ..
        })
    ));

    let duplicate_symbol = RESPONSE
        .replace(
            "\"symbol\": \"ETH-27MAR27-4000-C-USDT\"",
            "\"symbol\": \"BTC-27MAR27-70000-P-USDT\"",
        )
        .replace("\"optionsType\": \"Call\"", "\"optionsType\": \"Put\"");
    assert!(matches!(
        BybitOptionInstruments::parse(&duplicate_symbol),
        Err(BybitOptionParseError::DuplicateSymbol(_))
    ));

    let mut duplicate_id_value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    duplicate_id_value["result"]["list"][1]["symbolId"] = serde_json::json!(1001);
    let duplicate_id = serde_json::to_string(&duplicate_id_value).unwrap();
    assert!(matches!(
        BybitOptionInstruments::parse(&duplicate_id),
        Err(BybitOptionParseError::DuplicateSymbolId(1001))
    ));

    let missing_expiry = RESPONSE.replace(
        "\"deliveryTime\": \"1806134400000\"",
        "\"deliveryTime\": \"0\"",
    );
    assert!(matches!(
        BybitOptionInstruments::parse(&missing_expiry),
        Err(BybitOptionParseError::InvalidValue {
            field: "deliveryTime",
            ..
        })
    ));

    let invalid_tick = RESPONSE.replace("\"tickSize\": \"0.1\"", "\"tickSize\": \"0\"");
    assert!(matches!(
        BybitOptionInstruments::parse(&invalid_tick),
        Err(BybitOptionParseError::InvalidValue {
            field: "tickSize",
            ..
        })
    ));
}
