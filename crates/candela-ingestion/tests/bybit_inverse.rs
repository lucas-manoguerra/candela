use std::str::FromStr;

use candela_domain::{
    instrument::{
        ContractSize, OrderQuantityUnit, PriceIncrement, QuantityIncrement, TradingStatus,
    },
    market::AssetCode,
    market_data::{MarketTimestamp, Notional, Price, Volume},
};
use candela_ingestion::providers::bybit::inverse::{
    BybitInverseContractKind, BybitInverseInstruments, BybitInverseParseError,
};

const RESPONSE: &str = include_str!("fixtures/bybit_inverse_instruments.json");

#[test]
fn parses_inverse_contracts_and_preserves_page_order_and_cursor() {
    let response = BybitInverseInstruments::parse(RESPONSE).unwrap();
    assert_eq!(response.instruments().len(), 2);
    assert_eq!(response.instruments()[0].symbol().as_str(), "BTCUSD");
    assert_eq!(response.instruments()[1].symbol().as_str(), "ETHUSDH27");
    assert_eq!(
        response.next_page_cursor(),
        "first%3DETHUSDH27%26last%3DETHUSDH27"
    );
}

#[test]
fn distinguishes_inverse_perpetual_and_expiry_lifecycle() {
    let response = BybitInverseInstruments::parse(RESPONSE).unwrap();
    let perpetual = &response.instruments()[0];
    assert_eq!(
        perpetual.contract_kind(),
        BybitInverseContractKind::Perpetual
    );
    assert_eq!(perpetual.provider_contract_type(), "InversePerpetual");
    assert_eq!(perpetual.provider_delivery_time(), Some("0"));
    assert_eq!(perpetual.delivery_time(), None);
    assert_eq!(perpetual.expiry(), None);
    assert_eq!(perpetual.perpetual_delisting_time(), None);

    let future = &response.instruments()[1];
    assert_eq!(
        future.contract_kind(),
        BybitInverseContractKind::DatedFuture
    );
    assert_eq!(future.provider_contract_type(), "InverseFutures");
    assert_eq!(
        future.expiry(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_800_000_000_000_000_000).unwrap())
    );
    assert_eq!(future.perpetual_delisting_time(), None);
    assert_eq!(
        future.delivery_fee_rate(),
        Some(Price::from_str("0.0005").unwrap())
    );
}

#[test]
fn represents_inverse_order_quantity_as_usd_contracts() {
    let response = BybitInverseInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USD");
    assert_eq!(btc.settlement_asset().unwrap().as_str(), "BTC");

    let expected = OrderQuantityUnit::Contracts(
        ContractSize::new(
            Volume::from_str("1").unwrap(),
            AssetCode::new("USD").unwrap(),
        )
        .unwrap(),
    );
    assert_eq!(btc.order_quantity_unit(), &expected);

    let lot = btc.lot_size_filter().unwrap();
    assert_eq!(lot.minimum_quantity.value(), Volume::from_str("1").unwrap());
    assert_eq!(
        lot.quantity_step,
        QuantityIncrement::new(Volume::from_str("1").unwrap()).unwrap()
    );
    assert_eq!(
        lot.maximum_order_quantity,
        Some(Volume::from_str("1000000").unwrap())
    );
    assert_eq!(
        lot.maximum_market_order_quantity,
        Some(Volume::from_str("500000").unwrap())
    );
    assert_eq!(lot.minimum_notional, Some(Notional::from_str("5").unwrap()));
}

#[test]
fn preserves_exact_filters_settlement_funding_and_provider_metadata() {
    let response = BybitInverseInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    assert_eq!(btc.symbol_id(), Some(1));
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.provider_status(), "Trading");
    assert_eq!(
        btc.launch_time(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_585_526_400_000_000_000).unwrap())
    );
    assert_eq!(btc.unified_margin_trade(), Some(true));
    assert_eq!(btc.funding_interval_minutes(), Some(480));
    assert_eq!(btc.copy_trading(), Some("both"));
    assert_eq!(
        btc.upper_funding_rate(),
        Some(Price::from_str("0.00375").unwrap())
    );
    assert_eq!(
        btc.lower_funding_rate(),
        Some(Price::from_str("-0.00375").unwrap())
    );
    assert_eq!(btc.display_name(), Some("BTCUSD Perpetual"));
    assert_eq!(btc.full_name(), Some("Bitcoin"));
    assert_eq!(btc.tags(), &["ST"]);
    assert_eq!(btc.forbid_unrealized_profit_withdrawal(), Some(false));

    let leverage = btc.leverage_filter().unwrap();
    assert_eq!(leverage.minimum, Price::from_str("1").unwrap());
    assert_eq!(leverage.maximum, Price::from_str("100").unwrap());
    assert_eq!(leverage.step, Price::from_str("0.01").unwrap());

    let price = btc.price_filter().unwrap();
    assert_eq!(price.minimum, Some(Price::from_str("0.5").unwrap()));
    assert_eq!(price.maximum, Some(Price::from_str("999999").unwrap()));
    assert_eq!(
        price.tick_size,
        PriceIncrement::new(Price::from_str("0.5").unwrap()).unwrap()
    );

    let risk = btc.risk_parameters().unwrap();
    assert_eq!(risk.price_limit_ratio_x.as_deref(), Some("0.01"));
    assert_eq!(risk.price_limit_ratio_y.as_deref(), Some("0.02"));
}

#[test]
fn maps_pending_and_pre_listing_states_without_losing_auction_metadata() {
    let mut value: serde_json::Value = serde_json::from_str(RESPONSE).unwrap();
    let instrument = &mut value["result"]["list"][0];
    instrument["status"] = serde_json::Value::String("PendingOpen".to_owned());
    instrument["isPreListing"] = serde_json::Value::Bool(true);
    instrument["preListingInfo"] = serde_json::json!({
        "curAuctionPhase": "ContinuousTrading",
        "phases": [
            {"phase": "CallAuction", "startTime": "1790000000000", "endTime": "1790000300000"},
            {"phase": "ContinuousTrading", "startTime": "1790000600000", "endTime": ""}
        ],
        "auctionFeeInfo": {
            "auctionFeeRate": "0",
            "takerFeeRate": "0.001",
            "makerFeeRate": "0.0004"
        },
        "skipCallAuction": false
    });
    let json = serde_json::to_string(&value).unwrap();
    let response = BybitInverseInstruments::parse(&json).unwrap();
    assert_eq!(response.instruments()[0].status(), TradingStatus::PreLaunch);
    let prelisting = response.instruments()[0].pre_listing_info().unwrap();
    assert_eq!(
        prelisting.current_auction_phase.as_deref(),
        Some("ContinuousTrading")
    );
    assert_eq!(prelisting.phases.len(), 2);
    assert!(prelisting.phases[0].end_time.is_some());
    assert_eq!(prelisting.phases[1].end_time, None);
    assert_eq!(prelisting.skip_call_auction, Some(false));
}
#[test]
fn rejects_api_errors_wrong_category_duplicate_identity_and_invalid_expiry() {
    let api_error = r#"{"retCode":10001,"retMsg":"failed","result":{"category":"inverse","list":[],"nextPageCursor":""}}"#;
    assert!(matches!(
        BybitInverseInstruments::parse(api_error),
        Err(BybitInverseParseError::ApiError { code, .. }) if code == "10001"
    ));

    let wrong_category = RESPONSE.replace("\"category\": \"inverse\"", "\"category\": \"linear\"");
    assert!(matches!(
        BybitInverseInstruments::parse(&wrong_category),
        Err(BybitInverseParseError::InvalidValue {
            field: "result.category",
            ..
        })
    ));

    let duplicate_symbol = RESPONSE.replace("\"symbol\": \"ETHUSDH27\"", "\"symbol\": \"BTCUSD\"");
    assert!(matches!(
        BybitInverseInstruments::parse(&duplicate_symbol),
        Err(BybitInverseParseError::DuplicateSymbol(symbol)) if symbol == "BTCUSD"
    ));

    let duplicate_id = RESPONSE.replace("\"symbolId\": 2", "\"symbolId\": 1");
    assert!(matches!(
        BybitInverseInstruments::parse(&duplicate_id),
        Err(BybitInverseParseError::DuplicateSymbolId(1))
    ));

    let missing_expiry = RESPONSE.replace(
        "\"deliveryTime\": \"1800000000000\"",
        "\"deliveryTime\": \"0\"",
    );
    assert!(matches!(
        BybitInverseInstruments::parse(&missing_expiry),
        Err(BybitInverseParseError::InvalidValue {
            field: "deliveryTime",
            ..
        })
    ));

    let invalid_tick = RESPONSE.replace("\"tickSize\": \"0.5\"", "\"tickSize\": \"0\"");
    assert!(matches!(
        BybitInverseInstruments::parse(&invalid_tick),
        Err(BybitInverseParseError::InvalidValue {
            field: "tickSize",
            ..
        })
    ));
}

#[test]
fn treats_perpetual_delivery_time_as_delisting_not_expiry() {
    let json = RESPONSE.replace(
        "\"deliveryTime\": \"0\"",
        "\"deliveryTime\": \"1795000000000\"",
    );
    let response = BybitInverseInstruments::parse(&json).unwrap();
    let perpetual = &response.instruments()[0];
    let delisting = MarketTimestamp::from_unix_nanoseconds(1_795_000_000_000_000_000).unwrap();
    assert_eq!(
        perpetual.contract_kind(),
        BybitInverseContractKind::Perpetual
    );
    assert_eq!(perpetual.delivery_time(), Some(delisting));
    assert_eq!(perpetual.perpetual_delisting_time(), Some(delisting));
    assert_eq!(perpetual.expiry(), None);
}

#[test]
fn preserves_unknown_contract_types_without_fabricating_expiry() {
    let json = RESPONSE.replace(
        "\"contractType\": \"InversePerpetual\"",
        "\"contractType\": \"InverseNextGeneration\"",
    );
    let response = BybitInverseInstruments::parse(&json).unwrap();
    let instrument = &response.instruments()[0];
    assert_eq!(
        instrument.contract_kind(),
        BybitInverseContractKind::Unknown
    );
    assert_eq!(instrument.provider_contract_type(), "InverseNextGeneration");
    assert_eq!(instrument.expiry(), None);
}
