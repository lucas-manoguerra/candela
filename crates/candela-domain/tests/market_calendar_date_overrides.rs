use candela_domain::market_calendar::{
    DstDisambiguation, LocalTime, MarketCalendar, MarketCalendarError,
    MarketCalendarResolutionError, MarketDateOverride, MarketDateOverrideError, OverrideSession,
    OverrideSessionError, SessionEndDay, SessionResolutionError, SessionTemplate, TimeZoneId,
    TradingDate, TradingDateError, TradingDays, Weekday,
};

fn time(hour: u8, minute: u8) -> LocalTime {
    LocalTime::new(hour, minute, 0).expect("valid local time")
}

fn weekly(days: &[Weekday], start: (u8, u8), end: (u8, u8)) -> SessionTemplate {
    SessionTemplate::new(
        TimeZoneId::new("Etc/UTC").unwrap(),
        TradingDays::new(days.iter().copied()).unwrap(),
        time(start.0, start.1),
        time(end.0, end.1),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap()
}

fn date(year: i32, month: u8, day: u8) -> TradingDate {
    TradingDate::new(year, month, day).unwrap()
}

fn replacement(start: (u8, u8), end: (u8, u8)) -> OverrideSession {
    OverrideSession::new(
        time(start.0, start.1),
        time(end.0, end.1),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap()
}

#[test]
fn validates_gregorian_trading_dates_including_leap_days() {
    assert_eq!(date(2024, 2, 29).day(), 29);
    assert_eq!(TradingDate::new(2023, 2, 29), Err(TradingDateError));
    assert_eq!(TradingDate::new(2024, 13, 1), Err(TradingDateError));
}

#[test]
fn validates_one_off_session_boundary_order_and_overlaps() {
    assert_eq!(
        OverrideSession::new(
            time(10, 0),
            time(9, 0),
            SessionEndDay::SameDay,
            DstDisambiguation::Reject
        ),
        Err(OverrideSessionError)
    );
    assert_eq!(
        MarketDateOverride::replace_sessions(date(2024, 7, 4), []),
        Err(MarketDateOverrideError::EmptyReplacement)
    );
    assert_eq!(
        MarketDateOverride::replace_sessions(
            date(2024, 7, 4),
            [replacement((9, 0), (12, 0)), replacement((11, 0), (13, 0))]
        ),
        Err(MarketDateOverrideError::OverlappingSessions)
    );
}

#[test]
fn closure_suppresses_recurring_sessions_for_the_overridden_start_date() {
    let calendar = MarketCalendar::new([weekly(&[Weekday::Thursday], (9, 0), (16, 0))])
        .unwrap()
        .with_date_overrides([MarketDateOverride::closed(date(2024, 7, 4))])
        .unwrap();
    assert!(calendar.resolve_on(2024, 7, 4).unwrap().is_empty());
    assert_eq!(calendar.resolve_on(2024, 7, 11).unwrap().len(), 1);
}

#[test]
fn replacement_schedule_supports_late_open_and_early_close() {
    let calendar = MarketCalendar::new([weekly(&[Weekday::Thursday], (9, 0), (16, 0))])
        .unwrap()
        .with_date_overrides([MarketDateOverride::replace_sessions(
            date(2024, 7, 4),
            [replacement((11, 0), (13, 0))],
        )
        .unwrap()])
        .unwrap();
    let sessions = calendar.resolve_on(2024, 7, 4).unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(
        sessions[0].duration_nanoseconds(),
        2 * 60 * 60 * 1_000_000_000
    );
}

#[test]
fn rejects_duplicate_date_overrides() {
    let first = MarketDateOverride::closed(date(2024, 7, 4));
    let second = MarketDateOverride::closed(date(2024, 7, 4));
    let calendar = MarketCalendar::new([weekly(&[Weekday::Thursday], (9, 0), (16, 0))]).unwrap();
    assert_eq!(
        calendar.with_date_overrides([first, second]),
        Err(MarketCalendarError::DuplicateDateOverride)
    );
}

#[test]
fn date_override_does_not_cancel_previous_date_overnight_session() {
    let overnight = SessionTemplate::new(
        TimeZoneId::new("Etc/UTC").unwrap(),
        TradingDays::new([Weekday::Wednesday]).unwrap(),
        time(22, 0),
        time(2, 0),
        SessionEndDay::NextDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let calendar = MarketCalendar::new([overnight])
        .unwrap()
        .with_date_overrides([MarketDateOverride::closed(date(2024, 7, 4))])
        .unwrap();
    assert!(calendar.resolve_on(2024, 7, 4).unwrap().is_empty());
    assert_eq!(calendar.resolve_on(2024, 7, 3).unwrap().len(), 1);
}

#[test]
fn overnight_replacement_is_checked_against_following_date_sessions() {
    let weekly_tuesday = weekly(&[Weekday::Tuesday], (1, 0), (4, 0));
    let calendar = MarketCalendar::new([weekly_tuesday])
        .unwrap()
        .with_date_overrides([MarketDateOverride::replace_sessions(
            date(2024, 7, 1),
            [OverrideSession::new(
                time(22, 0),
                time(2, 0),
                SessionEndDay::NextDay,
                DstDisambiguation::Reject,
            )
            .unwrap()],
        )
        .unwrap()])
        .unwrap();
    // July 1 is Monday; the Tuesday session overlaps the Monday overnight override.
    assert!(calendar.resolve_on(2024, 7, 1).is_err());
}

#[test]
fn replacement_sessions_apply_their_dst_disambiguation_policy() {
    let recurring = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Monday]).unwrap(),
        time(9, 0),
        time(16, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let special = OverrideSession::new(
        time(1, 30),
        time(2, 30),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let calendar = MarketCalendar::new([recurring])
        .unwrap()
        .with_date_overrides([
            MarketDateOverride::replace_sessions(date(2024, 11, 3), [special]).unwrap(),
        ])
        .unwrap();
    assert_eq!(
        calendar.resolve_on(2024, 11, 3),
        Err(MarketCalendarResolutionError::Session(
            SessionResolutionError::UnresolvableBoundary
        )),
    );
}
