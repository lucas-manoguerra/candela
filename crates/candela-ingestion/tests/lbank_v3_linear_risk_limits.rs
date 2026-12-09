use std::str::FromStr;

use candela_domain::market_data::{Notional, Price};
use candela_ingestion::providers::lbank::risk_limits::{
    LbankLinearRiskLimits, LbankRiskLimitParseError,
};

const RISK_LIMITS: &str = include_str!("fixtures/lbank_v3_linear_risk_limits.json");

#[test]
fn parses_multiple_symbol_scoped_risk_tiers_in_provider_order() {
    let response = LbankLinearRiskLimits::parse(RISK_LIMITS).unwrap();
    assert_eq!(response.tiers().len(), 2);
    assert_eq!(response.tiers()[0].id(), "1");
    assert_eq!(response.tiers()[1].id(), "2");
    assert_eq!(response.tiers()[0].symbol().as_str(), "BTCUSDT");
}

#[test]
fn preserves_exact_risk_values_margin_rates_and_leverage() {
    let response = LbankLinearRiskLimits::parse(RISK_LIMITS).unwrap();
    let first = &response.tiers()[0];
    assert_eq!(
        first.risk_limit_value(),
        Notional::from_str("500000000000000").unwrap()
    );
    assert_eq!(
        first.maintenance_margin_ratio(),
        Price::from_str("0.002").unwrap()
    );
    assert_eq!(
        first.initial_margin_rate(),
        Price::from_str("0.01").unwrap()
    );
    assert_eq!(first.maximum_leverage(), Price::from_str("100").unwrap());
    assert_eq!(first.maintenance_margin_deduction(), Notional::zero());

    let second = &response.tiers()[1];
    assert_eq!(second.maximum_leverage(), Price::from_str("50").unwrap());
    assert_eq!(
        second.maintenance_margin_deduction(),
        Notional::from_str("1500").unwrap()
    );
}

#[test]
fn rejects_api_errors_duplicate_tiers_and_invalid_margin_values() {
    let api_error = r#"{"code":400,"message":"bad request","data":{"list":[]}}"#;
    assert!(matches!(
        LbankLinearRiskLimits::parse(api_error),
        Err(LbankRiskLimitParseError::ApiError { code: 400, .. })
    ));

    let duplicate = RISK_LIMITS.replace(r#""id":"2""#, r#""id":"1""#);
    assert!(matches!(
        LbankLinearRiskLimits::parse(&duplicate),
        Err(LbankRiskLimitParseError::DuplicateTier { id, .. }) if id == "1"
    ));

    let invalid_margin = RISK_LIMITS.replace(r#""initialMargin":"0.01""#, r#""initialMargin":"0""#);
    assert!(matches!(
        LbankLinearRiskLimits::parse(&invalid_margin),
        Err(LbankRiskLimitParseError::InvalidValue {
            field: "initialMargin",
            ..
        })
    ));
}

#[test]
fn rejects_negative_notional_values() {
    let negative = RISK_LIMITS.replace(r#""mmDeduction":"1500""#, r#""mmDeduction":"-1500""#);
    assert!(matches!(
        LbankLinearRiskLimits::parse(&negative),
        Err(LbankRiskLimitParseError::InvalidValue {
            field: "mmDeduction",
            ..
        })
    ));
}
