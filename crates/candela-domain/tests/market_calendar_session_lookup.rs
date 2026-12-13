use candela_domain::{
    market_calendar::{
        DstDisambiguation, LocalTime, MarketCalendar, MarketDateOverride, SessionEndDay,
        SessionTemplate, TimeZoneId, TradingDate, TradingDays, Weekday,
    },
    market_data::MarketTimestamp,
};

fn time(hour: u8, minute: u8) -> LocalTime {
    LocalTime::new(hour, minute, 0).unwrap()
}

fn utc_timestamp(value: &str) -> MarketTimestamp {
    value.parse().unwrap()
}

fn overnight_calendar() -> MarketCalendar {
    let session = SessionTemplate::new(
        TimeZoneId::new("Etc/UTC").unwrap(),
        TradingDays::new([Weekday::Monday]).unwrap(),
        time(22, 0),
        time(2, 0),
        SessionEndDay::NextDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    MarketCalendar::new([session]).unwrap()
}

#[test]
fn finds_overnight_session_after_midnight_and_preserves_start_date() {
    let calendar = overnight_calendar();
    let session = calendar
        .session_containing(utc_timestamp("2024-06-18T01:00:00Z"))
        .unwrap()
        .unwrap();

    assert_eq!(session.trading_date().year(), 2024);
    assert_eq!(session.trading_date().month(), 6);
    assert_eq!(session.trading_date().day(), 17);
    assert_eq!(
        session.start_unix_nanoseconds(),
        utc_timestamp("2024-06-17T22:00:00Z").as_unix_nanoseconds()
    );
    assert_eq!(
        session.end_unix_nanoseconds(),
        utc_timestamp("2024-06-18T02:00:00Z").as_unix_nanoseconds()
    );
}

#[test]
fn session_start_is_inclusive_and_session_end_is_exclusive() {
    let calendar = overnight_calendar();

    assert!(
        calendar
            .session_containing(utc_timestamp("2024-06-17T22:00:00Z"))
            .unwrap()
            .is_some()
    );
    assert!(
        calendar
            .session_containing(utc_timestamp("2024-06-18T02:00:00Z"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn returns_none_when_timestamp_is_outside_all_sessions() {
    let calendar = overnight_calendar();

    assert!(
        calendar
            .session_containing(utc_timestamp("2024-06-17T21:59:59.999999999Z"))
            .unwrap()
            .is_none()
    );
    assert!(
        calendar
            .session_containing(utc_timestamp("2024-06-18T12:00:00Z"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn resolves_local_date_before_lookup_in_the_calendar_timezone() {
    let session = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Monday]).unwrap(),
        time(9, 30),
        time(16, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let calendar = MarketCalendar::new([session]).unwrap();

    let found = calendar
        .session_containing(utc_timestamp("2024-06-17T14:00:00Z"))
        .unwrap()
        .unwrap();
    assert_eq!(found.trading_date().day(), 17);
    assert_eq!(
        found.start_unix_nanoseconds(),
        utc_timestamp("2024-06-17T13:30:00Z").as_unix_nanoseconds()
    );
}

#[test]
fn closure_on_following_date_does_not_cancel_previous_overnight_session() {
    let calendar = overnight_calendar()
        .with_date_overrides([MarketDateOverride::closed(
            TradingDate::new(2024, 6, 18).unwrap(),
        )])
        .unwrap();

    let session = calendar
        .session_containing(utc_timestamp("2024-06-18T01:00:00Z"))
        .unwrap()
        .unwrap();
    assert_eq!(session.trading_date().day(), 17);
}

#[test]
fn ignores_unrelated_previous_date_same_day_dst_boundary() {
    let sunday_gap = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Sunday]).unwrap(),
        time(2, 30),
        time(4, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let monday = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Monday]).unwrap(),
        time(9, 30),
        time(16, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let calendar = MarketCalendar::new([sunday_gap, monday]).unwrap();

    let found = calendar
        .session_containing(utc_timestamp("2024-03-11T15:00:00Z"))
        .unwrap()
        .unwrap();
    assert_eq!(found.trading_date().day(), 11);
}
