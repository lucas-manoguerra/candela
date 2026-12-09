use std::str::FromStr;

use candela_domain::{
    instrument::{PriceIncrement, TradingStatus},
    market_data::{MarketTimestamp, Notional, Price, Volume},
};
use candela_ingestion::providers::bybit::linear::{
    BybitLinearContractKind, BybitLinearInstruments, BybitLinearParseError,
};

const RESPONSE: &str = include_str!("fixtures/bybit_linear_instruments.json");

#[test]
fn parses_linear_contracts_and_preserves_provider_order_and_cursor() {
    let response = BybitLinearInstruments::parse(RESPONSE).unwrap();
    assert_eq!(response.instruments().len(), 2);
    assert_eq!(response.instruments()[0].symbol().as_str(), "BTCUSDT");
    assert_eq!(response.instruments()[1].symbol().as_str(), "BIOUSDT");
    assert_eq!(
        response.next_page_cursor(),
        "first%3DBIOUSDT%26last%3DBIOUSDT"
    );
}

#[test]
fn distinguishes_perpetual_and_dated_lifecycle_without_misusing_delivery_time() {
    let response = BybitLinearInstruments::parse(RESPONSE).unwrap();
    let perpetual = &response.instruments()[0];
    assert_eq!(perpetual.provider_contract_type(), "LinearPerpetual");
    assert_eq!(
        perpetual.contract_kind(),
        BybitLinearContractKind::Perpetual
    );
    assert_eq!(perpetual.provider_delivery_time(), Some("0"));
    assert_eq!(perpetual.delivery_time(), None);
    assert_eq!(perpetual.expiry(), None);
    assert_eq!(perpetual.perpetual_delisting_time(), None);

    let dated_json = RESPONSE
        .replace(
            "\"contractType\": \"LinearPerpetual\"",
            "\"contractType\": \"LinearFutures\"",
        )
        .replace(
            "\"deliveryTime\": \"0\"",
            "\"deliveryTime\": \"1767225600000\"",
        );
    let dated = BybitLinearInstruments::parse(&dated_json).unwrap();
    assert_eq!(
        dated.instruments()[0].contract_kind(),
        BybitLinearContractKind::DatedFuture
    );
    assert_eq!(
        dated.instruments()[0].expiry(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_767_225_600_000_000_000).unwrap())
    );
}

#[test]
fn preserves_exact_market_constraints_and_provider_capabilities() {
    let response = BybitLinearInstruments::parse(RESPONSE).unwrap();
    let btc = &response.instruments()[0];
    assert_eq!(btc.symbol_id(), Some(5));
    assert_eq!(btc.base_asset().as_str(), "BTC");
    assert_eq!(btc.quote_asset().as_str(), "USDT");
    assert_eq!(btc.settlement_asset().unwrap().as_str(), "USDT");
    assert_eq!(btc.status(), TradingStatus::Trading);
    assert_eq!(btc.provider_status(), "Trading");
    assert_eq!(
        btc.launch_time(),
        Some(MarketTimestamp::from_unix_nanoseconds(1_585_526_400_000_000_000).unwrap())
    );
    assert_eq!(btc.delivery_fee_rate(), None);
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
    assert_eq!(btc.price_scale(), Some("2"));
    assert!(btc.tags().is_empty());
    assert_eq!(btc.forbid_unrealized_profit_withdrawal(), None);

    let leverage = btc.leverage_filter().unwrap();
    assert_eq!(leverage.minimum, Price::from_str("1").unwrap());
    assert_eq!(leverage.maximum, Price::from_str("100.00").unwrap());
    assert_eq!(leverage.step, Price::from_str("0.01").unwrap());

    let price = btc.price_filter().unwrap();
    assert_eq!(price.minimum, Some(Price::from_str("0.10").unwrap()));
    assert_eq!(price.maximum, Some(Price::from_str("1999999.80").unwrap()));
    assert_eq!(
        price.tick_size,
        PriceIncrement::new(Price::from_str("0.10").unwrap()).unwrap()
    );

    let lot = btc.lot_size_filter().unwrap();
    assert_eq!(
        lot.minimum_quantity.value(),
        Volume::from_str("0.001").unwrap()
    );
    assert_eq!(
        lot.maximum_order_quantity,
        Some(Volume::from_str("1190.000").unwrap())
    );
    assert_eq!(
        lot.maximum_market_order_quantity,
        Some(Volume::from_str("500.000").unwrap())
    );
    assert_eq!(
        lot.quantity_step.value(),
        Volume::from_str("0.001").unwrap()
    );
    assert_eq!(lot.minimum_notional, Some(Notional::from_str("5").unwrap()));
    assert_eq!(
        lot.deprecated_post_only_maximum_order_quantity,
        Some(Volume::from_str("1190.000").unwrap())
    );

    let risk = btc.risk_parameters().unwrap();
    assert_eq!(risk.price_limit_ratio_x.as_deref(), Some("0.01"));
    assert_eq!(risk.price_limit_ratio_y.as_deref(), Some("0.02"));
}

#[test]
fn preserves_pre_listing_auction_phases_and_open_ended_phase_times() {
    let response = BybitLinearInstruments::parse(RESPONSE).unwrap();
    let prelisting = &response.instruments()[1];
    assert_eq!(prelisting.status(), TradingStatus::PreLaunch);
    assert_eq!(prelisting.is_pre_listing(), Some(true));
    let info = prelisting.pre_listing_info().unwrap();
    assert_eq!(
        info.current_auction_phase.as_deref(),
        Some("ContinuousTrading")
    );
    assert_eq!(info.phases.len(), 2);
    assert_eq!(info.phases[0].phase, "CallAuction");
    assert_eq!(info.phases[0].end_time_raw, "1735116600000");
    assert!(info.phases[0].end_time.is_some());
    assert_eq!(info.phases[1].phase, "ContinuousTrading");
    assert_eq!(info.phases[1].end_time_raw, "");
    assert_eq!(info.phases[1].end_time, None);
    let fees = info.auction_fee_info.unwrap();
    assert_eq!(fees.auction_fee_rate, Some(Price::from_str("0").unwrap()));
    assert_eq!(fees.taker_fee_rate, Some(Price::from_str("0.001").unwrap()));
    assert_eq!(
        fees.maker_fee_rate,
        Some(Price::from_str("0.0004").unwrap())
    );
}

#[test]
fn maps_pending_open_conservatively_and_preserves_unknown_contract_types() {
    let pending = RESPONSE.replace("\"status\": \"Trading\"", "\"status\": \"PendingOpen\"");
    let response = BybitLinearInstruments::parse(&pending).unwrap();
    assert_eq!(response.instruments()[0].status(), TradingStatus::PreLaunch);

    let unknown = RESPONSE.replace(
        "\"contractType\": \"LinearPerpetual\"",
        "\"contractType\": \"FutureLinearVNext\"",
    );
    let response = BybitLinearInstruments::parse(&unknown).unwrap();
    assert_eq!(
        response.instruments()[0].contract_kind(),
        BybitLinearContractKind::Unknown
    );
    assert_eq!(
        response.instruments()[0].provider_contract_type(),
        "FutureLinearVNext"
    );
    assert_eq!(response.instruments()[0].expiry(), None);
}

#[test]
fn rejects_api_errors_wrong_category_duplicate_identity_and_invalid_expiry() {
    let api_error = r#"{"retCode":10001,"retMsg":"failed","result":{"category":"linear","list":[],"nextPageCursor":""}}"#;
    assert!(
        matches!(BybitLinearInstruments::parse(api_error), Err(BybitLinearParseError::ApiError { code, .. }) if code == "10001")
    );

    let wrong_category = RESPONSE.replace("\"category\": \"linear\"", "\"category\": \"inverse\"");
    assert!(matches!(
        BybitLinearInstruments::parse(&wrong_category),
        Err(BybitLinearParseError::InvalidValue {
            field: "result.category",
            ..
        })
    ));

    let duplicate_symbol = RESPONSE.replace("\"symbol\": \"BIOUSDT\"", "\"symbol\": \"BTCUSDT\"");
    assert!(
        matches!(BybitLinearInstruments::parse(&duplicate_symbol), Err(BybitLinearParseError::DuplicateSymbol(symbol)) if symbol == "BTCUSDT")
    );

    let duplicate_id = RESPONSE.replace(
        "\"symbol\": \"BIOUSDT\"",
        "\"symbolId\": 5,\n        \"symbol\": \"BIOUSDT\"",
    );
    assert!(matches!(
        BybitLinearInstruments::parse(&duplicate_id),
        Err(BybitLinearParseError::DuplicateSymbolId(5))
    ));

    let missing_expiry = RESPONSE.replace(
        "\"contractType\": \"LinearPerpetual\"",
        "\"contractType\": \"LinearFutures\"",
    );
    assert!(matches!(
        BybitLinearInstruments::parse(&missing_expiry),
        Err(BybitLinearParseError::InvalidValue {
            field: "deliveryTime",
            ..
        })
    ));

    let invalid_tick = RESPONSE.replace("\"tickSize\": \"0.10\"", "\"tickSize\": \"0\"");
    assert!(matches!(
        BybitLinearInstruments::parse(&invalid_tick),
        Err(BybitLinearParseError::InvalidValue {
            field: "tickSize",
            ..
        })
    ));
}

#[test]
fn treats_nonzero_perpetual_delivery_time_as_delisting_not_expiry() {
    let json = RESPONSE.replace(
        "\"deliveryTime\": \"0\"",
        "\"deliveryTime\": \"1767225600000\"",
    );
    let response = BybitLinearInstruments::parse(&json).unwrap();
    let perpetual = &response.instruments()[0];
    let delisting = MarketTimestamp::from_unix_nanoseconds(1_767_225_600_000_000_000).unwrap();
    assert_eq!(
        perpetual.contract_kind(),
        BybitLinearContractKind::Perpetual
    );
    assert_eq!(perpetual.delivery_time(), Some(delisting));
    assert_eq!(perpetual.perpetual_delisting_time(), Some(delisting));
    assert_eq!(perpetual.expiry(), None);
}

#[test]
fn requires_pre_listing_details_when_provider_marks_contract_as_pre_listing() {
    let response = r#"{"retCode":0,"result":{"category":"linear","nextPageCursor":"","list":[{"symbol":"XUSDT","contractType":"LinearPerpetual","status":"Trading","baseCoin":"X","quoteCoin":"USDT","deliveryTime":"0","isPreListing":true,"preListingInfo":null}]}}"#;
    assert!(matches!(
        BybitLinearInstruments::parse(response),
        Err(BybitLinearParseError::MissingField("preListingInfo"))
    ));
}
