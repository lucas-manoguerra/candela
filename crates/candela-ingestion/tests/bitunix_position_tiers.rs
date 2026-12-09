use std::str::FromStr;

use candela_domain::market_data::{Notional, Price};
use candela_ingestion::providers::bitunix::position_tiers::{
    BitunixPositionTierParseError, BitunixPositionTiers,
};

const TIERS: &str = include_str!("fixtures/bitunix_position_tiers.json");

#[test]
fn parses_symbol_scoped_position_tiers_in_provider_order() {
    let response = BitunixPositionTiers::parse(TIERS).unwrap();
    assert_eq!(response.tiers().len(), 2);
    assert_eq!(response.tiers()[0].symbol().as_str(), "BTCUSDT");
    assert_eq!(response.tiers()[0].level(), 1);
    assert_eq!(response.tiers()[1].level(), 2);
}

#[test]
fn preserves_exact_tier_values_leverage_and_maintenance_margin() {
    let response = BitunixPositionTiers::parse(TIERS).unwrap();
    let first = &response.tiers()[0];
    assert_eq!(first.start_value(), Notional::from_str("0").unwrap());
    assert_eq!(first.end_value(), Notional::from_str("50000").unwrap());
    assert_eq!(first.leverage(), 125);
    assert_eq!(
        first.maintenance_margin_rate(),
        Price::from_str("0.004").unwrap()
    );

    let second = &response.tiers()[1];
    assert_eq!(second.start_value(), Notional::from_str("50000").unwrap());
    assert_eq!(second.end_value(), Notional::from_str("200000").unwrap());
    assert_eq!(second.leverage(), 100);
    assert_eq!(
        second.maintenance_margin_rate(),
        Price::from_str("0.005").unwrap()
    );
}

#[test]
fn rejects_api_errors_duplicate_tiers_and_invalid_values() {
    let api_error = r#"{"code":10001,"msg":"failed","data":[]}"#;
    assert!(matches!(
        BitunixPositionTiers::parse(api_error),
        Err(BitunixPositionTierParseError::ApiError { code, .. }) if code == "10001"
    ));

    let duplicate = TIERS.replace(r#""level":2"#, r#""level":1"#);
    assert!(matches!(
        BitunixPositionTiers::parse(&duplicate),
        Err(BitunixPositionTierParseError::DuplicateTier { level: 1, .. })
    ));

    let invalid_rate = TIERS.replace(
        r#""maintenanceMarginRate":"0.004""#,
        r#""maintenanceMarginRate":"0""#,
    );
    assert!(matches!(
        BitunixPositionTiers::parse(&invalid_rate),
        Err(BitunixPositionTierParseError::InvalidValue {
            field: "maintenanceMarginRate",
            ..
        })
    ));
}

#[test]
fn rejects_reversed_tier_bounds_and_zero_leverage() {
    let reversed = TIERS.replace(
        r#""startValue":"0","endValue":"50000""#,
        r#""startValue":"60000","endValue":"50000""#,
    );
    assert!(matches!(
        BitunixPositionTiers::parse(&reversed),
        Err(BitunixPositionTierParseError::InvalidValue {
            field: "startValue/endValue",
            ..
        })
    ));

    let zero_leverage = TIERS.replace(r#""leverage":125"#, r#""leverage":0"#);
    assert!(matches!(
        BitunixPositionTiers::parse(&zero_leverage),
        Err(BitunixPositionTierParseError::InvalidValue {
            field: "leverage",
            ..
        })
    ));
}
