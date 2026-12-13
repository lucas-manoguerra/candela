use candela_domain::market_calendar::{
    DstDisambiguation, LocalTime, LocalTimeError, SessionEndDay, SessionResolutionError,
    SessionTemplate, SessionTemplateError, TimeZoneId, TimeZoneIdError, TradingDays,
    TradingDaysError, Weekday,
};

fn time(hour: u8, minute: u8) -> LocalTime {
    LocalTime::new(hour, minute, 0).expect("valid test time")
}

fn days(values: &[Weekday]) -> TradingDays {
    TradingDays::new(values.iter().copied()).expect("non-empty test weekdays")
}

fn session(
    timezone: &str,
    active_days: &[Weekday],
    start: LocalTime,
    end: LocalTime,
    end_day: SessionEndDay,
    dst: DstDisambiguation,
) -> SessionTemplate {
    SessionTemplate::new(
        TimeZoneId::new(timezone).expect("valid timezone"),
        days(active_days),
        start,
        end,
        end_day,
        dst,
    )
    .expect("valid session template")
}

#[test]
fn validates_iana_timezone_identifiers() {
    let timezone = TimeZoneId::new("America/New_York").unwrap();
    assert_eq!(timezone.as_str(), "America/New_York");
    assert_eq!(TimeZoneId::new("Not/A_Timezone"), Err(TimeZoneIdError));
    assert_eq!(TimeZoneId::new(" America/New_York"), Err(TimeZoneIdError));
}

#[test]
fn validates_local_clock_components() {
    assert_eq!(LocalTime::new(23, 59, 59).unwrap().hour(), 23);
    assert_eq!(LocalTime::new(23, 59, 59).unwrap().minute(), 59);
    assert_eq!(LocalTime::new(23, 59, 59).unwrap().second(), 59);
    assert_eq!(LocalTime::new(24, 0, 0), Err(LocalTimeError));
    assert_eq!(LocalTime::new(12, 60, 0), Err(LocalTimeError));
    assert_eq!(LocalTime::new(12, 0, 60), Err(LocalTimeError));
}

#[test]
fn trading_days_are_non_empty_and_deduplicated() {
    assert_eq!(TradingDays::new([]), Err(TradingDaysError));
    let active = TradingDays::new([Weekday::Monday, Weekday::Monday]).unwrap();
    assert!(active.contains(Weekday::Monday));
    assert!(!active.contains(Weekday::Tuesday));
}

#[test]
fn validates_same_day_and_overnight_boundary_order() {
    let timezone = TimeZoneId::new("Etc/UTC").unwrap();
    let active = days(&[Weekday::Monday]);
    assert_eq!(
        SessionTemplate::new(
            timezone.clone(),
            active,
            time(16, 0),
            time(9, 0),
            SessionEndDay::SameDay,
            DstDisambiguation::Reject
        ),
        Err(SessionTemplateError::InvalidBoundaryOrder)
    );
    assert_eq!(
        SessionTemplate::new(
            timezone,
            active,
            time(9, 0),
            time(16, 0),
            SessionEndDay::NextDay,
            DstDisambiguation::Reject
        ),
        Err(SessionTemplateError::InvalidBoundaryOrder)
    );
}

#[test]
fn resolves_regular_session_to_utc_elapsed_time() {
    let template = session(
        "America/New_York",
        &[Weekday::Monday],
        time(9, 30),
        time(16, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    );
    let resolved = template.resolve_on(2024, 6, 3).unwrap().unwrap();
    assert_eq!(
        resolved.duration_nanoseconds(),
        6 * 60 * 60 * 1_000_000_000 + 30 * 60 * 1_000_000_000
    );
    assert!(resolved.start_unix_nanoseconds() < resolved.end_unix_nanoseconds());
}

#[test]
fn resolves_overnight_session_using_next_local_date() {
    let template = session(
        "Etc/UTC",
        &[Weekday::Monday],
        time(22, 0),
        time(2, 0),
        SessionEndDay::NextDay,
        DstDisambiguation::Reject,
    );
    let resolved = template.resolve_on(2024, 6, 3).unwrap().unwrap();
    assert_eq!(resolved.duration_nanoseconds(), 4 * 60 * 60 * 1_000_000_000);
}

#[test]
fn supports_full_day_session_with_equal_boundaries_on_next_day() {
    let template = session(
        "Etc/UTC",
        &[Weekday::Monday],
        time(0, 0),
        time(0, 0),
        SessionEndDay::NextDay,
        DstDisambiguation::Reject,
    );
    assert_eq!(
        template
            .resolve_on(2024, 6, 3)
            .unwrap()
            .unwrap()
            .duration_nanoseconds(),
        86_400_000_000_000
    );
}

#[test]
fn inactive_weekday_has_no_session() {
    let template = session(
        "Etc/UTC",
        &[Weekday::Monday],
        time(9, 0),
        time(16, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    );
    assert_eq!(template.resolve_on(2024, 6, 4).unwrap(), None);
}

#[test]
fn rejects_invalid_gregorian_dates() {
    let template = session(
        "Etc/UTC",
        &[Weekday::Monday],
        time(9, 0),
        time(16, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    );
    assert_eq!(
        template.resolve_on(2024, 2, 30),
        Err(SessionResolutionError::InvalidDate)
    );
}

#[test]
fn dst_gap_requires_explicit_compatible_policy_or_rejects() {
    let compatible = session(
        "America/New_York",
        &[Weekday::Sunday],
        time(2, 30),
        time(4, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Compatible,
    );
    assert_eq!(
        compatible
            .resolve_on(2024, 3, 10)
            .unwrap()
            .unwrap()
            .duration_nanoseconds(),
        30 * 60 * 1_000_000_000
    );
    let reject = session(
        "America/New_York",
        &[Weekday::Sunday],
        time(2, 30),
        time(4, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    );
    assert_eq!(
        reject.resolve_on(2024, 3, 10),
        Err(SessionResolutionError::UnresolvableBoundary)
    );
}

#[test]
fn dst_fold_policy_selects_earlier_or_later_instant() {
    let earlier = session(
        "America/New_York",
        &[Weekday::Sunday],
        time(1, 30),
        time(2, 30),
        SessionEndDay::SameDay,
        DstDisambiguation::Earlier,
    )
    .resolve_on(2024, 11, 3)
    .unwrap()
    .unwrap();
    let later = session(
        "America/New_York",
        &[Weekday::Sunday],
        time(1, 30),
        time(2, 30),
        SessionEndDay::SameDay,
        DstDisambiguation::Later,
    )
    .resolve_on(2024, 11, 3)
    .unwrap()
    .unwrap();
    assert_eq!(earlier.duration_nanoseconds(), 2 * 60 * 60 * 1_000_000_000);
    assert_eq!(later.duration_nanoseconds(), 60 * 60 * 1_000_000_000);
}
