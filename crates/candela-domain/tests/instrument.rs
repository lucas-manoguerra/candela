use candela_domain::instrument::{IdentifierError, Instrument, InstrumentId, Symbol, VenueId};

#[test]
fn instrument_id_is_opaque_and_preserves_value() {
    let id = InstrumentId::new("vendor:asset/123").unwrap();

    assert_eq!(id.as_str(), "vendor:asset/123");
    assert_eq!(id.to_string(), "vendor:asset/123");
}

#[test]
fn identifiers_reject_empty_surrounding_and_control_whitespace() {
    assert_eq!(InstrumentId::new(""), Err(IdentifierError));
    assert_eq!(InstrumentId::new(" asset"), Err(IdentifierError));
    assert_eq!(VenueId::new("venue\ncode"), Err(IdentifierError));
    assert_eq!(Symbol::new("  "), Err(IdentifierError));
}

#[test]
fn symbol_preserves_case_and_market_punctuation() {
    for value in ["AAPL", "BRK.B", "BTC-USD", "EUR/USD", "ESZ6", "^GSPC"] {
        assert_eq!(Symbol::new(value).unwrap().as_str(), value);
    }
}

#[test]
fn symbol_is_not_normalized() {
    let lower = Symbol::new("btc-usd").unwrap();
    let upper = Symbol::new("BTC-USD").unwrap();

    assert_ne!(lower, upper);
}

#[test]
fn instrument_keeps_identity_separate_from_listing_data() {
    let instrument = Instrument::new(
        InstrumentId::new("internal:42").unwrap(),
        Symbol::new("ABC").unwrap(),
        Some(VenueId::new("XNAS").unwrap()),
    );

    assert_eq!(instrument.id().as_str(), "internal:42");
    assert_eq!(instrument.symbol().as_str(), "ABC");
    assert_eq!(instrument.venue().unwrap().as_str(), "XNAS");
}

#[test]
fn instrument_can_exist_without_a_single_listing_venue() {
    let instrument = Instrument::new(
        InstrumentId::new("aggregated:crypto:btc").unwrap(),
        Symbol::new("BTC-USD").unwrap(),
        None,
    );

    assert!(instrument.venue().is_none());
}
