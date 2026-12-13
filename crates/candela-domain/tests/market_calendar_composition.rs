use candela_domain::market_calendar::{
    DstDisambiguation, LocalTime, MarketCalendar, MarketCalendarError,
    MarketCalendarResolutionError, SessionEndDay, SessionTemplate, TimeZoneId, TradingDays,
    Weekday,
};

fn time(hour: u8, minute: u8) -> LocalTime {
    LocalTime::new(hour, minute, 0).expect("valid test time")
}

fn template(
    timezone: &str,
    active_days: &[Weekday],
    start: (u8, u8),
    end: (u8, u8),
    end_day: SessionEndDay,
) -> SessionTemplate {
    SessionTemplate::new(
        TimeZoneId::new(timezone).expect("valid timezone"),
        TradingDays::new(active_days.iter().copied()).expect("non-empty weekdays"),
        time(start.0, start.1),
        time(end.0, end.1),
        end_day,
        DstDisambiguation::Reject,
    )
    .expect("valid session template")
}

#[test]
fn rejects_empty_market_calendars() {
    assert_eq!(
        MarketCalendar::new([]),
        Err(MarketCalendarError::EmptySchedule)
    );
}

#[test]
fn requires_a_single_timezone_for_all_sessions() {
    let morning = template(
        "America/New_York",
        &[Weekday::Monday],
        (9, 0),
        (12, 0),
        SessionEndDay::SameDay,
    );
    let afternoon = template(
        "Europe/London",
        &[Weekday::Monday],
        (13, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    assert_eq!(
        MarketCalendar::new([morning, afternoon]),
        Err(MarketCalendarError::MixedTimezones)
    );
}

#[test]
fn accepts_multiple_non_overlapping_segments_in_declaration_order() {
    let afternoon = template(
        "America/New_York",
        &[Weekday::Monday],
        (13, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    let morning = template(
        "America/New_York",
        &[Weekday::Monday],
        (9, 0),
        (12, 0),
        SessionEndDay::SameDay,
    );
    let calendar = MarketCalendar::new([afternoon.clone(), morning.clone()]).unwrap();
    assert_eq!(calendar.timezone().as_str(), "America/New_York");
    assert_eq!(calendar.sessions(), &[afternoon, morning]);
}

#[test]
fn rejects_overlapping_sessions_on_the_same_day() {
    let morning = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (9, 0),
        (12, 0),
        SessionEndDay::SameDay,
    );
    let overlapping = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (11, 0),
        (14, 0),
        SessionEndDay::SameDay,
    );
    assert_eq!(
        MarketCalendar::new([morning, overlapping]),
        Err(MarketCalendarError::OverlappingSessions)
    );
}

#[test]
fn rejects_overnight_overlap_with_the_following_weekday() {
    let overnight = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (22, 0),
        (2, 0),
        SessionEndDay::NextDay,
    );
    let next_morning = template(
        "Etc/UTC",
        &[Weekday::Tuesday],
        (1, 0),
        (4, 0),
        SessionEndDay::SameDay,
    );
    assert_eq!(
        MarketCalendar::new([overnight, next_morning]),
        Err(MarketCalendarError::OverlappingSessions)
    );
}

#[test]
fn detects_weekly_overlap_across_sunday_and_monday() {
    let sunday_overnight = template(
        "Etc/UTC",
        &[Weekday::Sunday],
        (22, 0),
        (2, 0),
        SessionEndDay::NextDay,
    );
    let monday_early = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (1, 0),
        (4, 0),
        SessionEndDay::SameDay,
    );
    assert_eq!(
        MarketCalendar::new([sunday_overnight, monday_early]),
        Err(MarketCalendarError::OverlappingSessions)
    );
}

#[test]
fn allows_adjacent_sessions_without_a_gap_or_overlap() {
    let morning = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (9, 0),
        (12, 0),
        SessionEndDay::SameDay,
    );
    let afternoon = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (12, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    assert!(MarketCalendar::new([morning, afternoon]).is_ok());
}

#[test]
fn resolves_all_active_sessions_sorted_by_utc_start() {
    let afternoon = template(
        "America/New_York",
        &[Weekday::Monday],
        (13, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    let morning = template(
        "America/New_York",
        &[Weekday::Monday],
        (9, 0),
        (12, 0),
        SessionEndDay::SameDay,
    );
    let calendar = MarketCalendar::new([afternoon, morning]).unwrap();
    let sessions = calendar.resolve_on(2024, 6, 3).unwrap();
    assert_eq!(sessions.len(), 2);
    assert!(sessions[0].start_unix_nanoseconds() < sessions[1].start_unix_nanoseconds());
    assert_eq!(
        sessions[0].duration_nanoseconds(),
        3 * 60 * 60 * 1_000_000_000
    );
    assert_eq!(
        sessions[1].duration_nanoseconds(),
        3 * 60 * 60 * 1_000_000_000
    );
}

#[test]
fn returns_empty_schedule_for_inactive_date() {
    let monday = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (9, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    let calendar = MarketCalendar::new([monday]).unwrap();
    assert!(calendar.resolve_on(2024, 6, 4).unwrap().is_empty());
}

#[test]
fn reports_dst_induced_overlap_when_gap_policy_moves_a_boundary() {
    let first = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Sunday]).unwrap(),
        time(1, 30),
        time(2, 30),
        SessionEndDay::SameDay,
        DstDisambiguation::Compatible,
    )
    .unwrap();
    let second = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Sunday]).unwrap(),
        time(3, 0),
        time(4, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let calendar = MarketCalendar::new([first, second]).unwrap();
    assert_eq!(
        calendar.resolve_on(2024, 3, 10),
        Err(MarketCalendarResolutionError::OverlappingResolvedSessions)
    );
}

#[test]
fn allows_adjacent_sessions_across_the_week_boundary() {
    let sunday = template(
        "Etc/UTC",
        &[Weekday::Sunday],
        (22, 0),
        (0, 0),
        SessionEndDay::NextDay,
    );
    let monday = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (0, 0),
        (4, 0),
        SessionEndDay::SameDay,
    );
    assert!(MarketCalendar::new([sunday, monday]).is_ok());
}

#[test]
fn propagates_invalid_date_errors_from_session_resolution() {
    let monday = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (9, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    let calendar = MarketCalendar::new([monday]).unwrap();
    assert_eq!(
        calendar.resolve_on(2024, 2, 30),
        Err(MarketCalendarResolutionError::Session(
            candela_domain::market_calendar::SessionResolutionError::InvalidDate
        ))
    );
}

#[test]
fn detects_dst_overlap_between_overnight_session_and_following_date() {
    let saturday_overnight = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Saturday]).unwrap(),
        time(22, 0),
        time(2, 30),
        SessionEndDay::NextDay,
        DstDisambiguation::Compatible,
    )
    .unwrap();
    let sunday_morning = template(
        "America/New_York",
        &[Weekday::Sunday],
        (3, 0),
        (4, 0),
        SessionEndDay::SameDay,
    );
    let calendar = MarketCalendar::new([saturday_overnight, sunday_morning]).unwrap();
    assert_eq!(
        calendar.resolve_on(2024, 3, 10),
        Err(MarketCalendarResolutionError::OverlappingResolvedSessions)
    );
}

#[test]
fn rejects_duplicate_recurring_templates() {
    let first = template(
        "Etc/UTC",
        &[Weekday::Monday],
        (9, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    let duplicate = first.clone();
    assert_eq!(
        MarketCalendar::new([first, duplicate]),
        Err(MarketCalendarError::OverlappingSessions)
    );
}

#[test]
fn ignores_unrelated_adjacent_same_day_sessions_during_dst_resolution() {
    let sunday_session = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Sunday]).unwrap(),
        time(2, 30),
        time(4, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let monday_session = template(
        "America/New_York",
        &[Weekday::Monday],
        (9, 0),
        (16, 0),
        SessionEndDay::SameDay,
    );
    let calendar = MarketCalendar::new([sunday_session, monday_session]).unwrap();
    assert_eq!(calendar.resolve_on(2024, 3, 11).unwrap().len(), 1);
}

#[test]
fn does_not_resolve_following_date_sessions_after_overnight_window_ends() {
    let overnight = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Saturday]).unwrap(),
        time(22, 0),
        time(1, 30),
        SessionEndDay::NextDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let unrelated_dst_gap = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Sunday]).unwrap(),
        time(4, 30),
        time(5, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let calendar = MarketCalendar::new([overnight, unrelated_dst_gap]).unwrap();
    assert_eq!(calendar.resolve_on(2024, 3, 9).unwrap().len(), 1);
}

#[test]
fn validates_following_midnight_boundary_when_overnight_session_ends_at_midnight() {
    let overnight = SessionTemplate::new(
        TimeZoneId::new("America/Sao_Paulo").unwrap(),
        TradingDays::new([Weekday::Saturday]).unwrap(),
        time(22, 0),
        time(0, 0),
        SessionEndDay::NextDay,
        DstDisambiguation::Compatible,
    )
    .unwrap();
    let following_midnight = SessionTemplate::new(
        TimeZoneId::new("America/Sao_Paulo").unwrap(),
        TradingDays::new([Weekday::Sunday]).unwrap(),
        time(0, 0),
        time(2, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    let calendar = MarketCalendar::new([overnight, following_midnight]).unwrap();
    assert_eq!(
        calendar.resolve_on(2018, 11, 3),
        Err(MarketCalendarResolutionError::Session(
            candela_domain::market_calendar::SessionResolutionError::UnresolvableBoundary,
        )),
    );
}

#[test]
fn detects_dst_overlap_when_following_start_moves_before_overnight_end() {
    let overnight = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Saturday]).unwrap(),
        time(22, 0),
        time(2, 0),
        SessionEndDay::NextDay,
        DstDisambiguation::Compatible,
    )
    .unwrap();
    let following = SessionTemplate::new(
        TimeZoneId::new("America/New_York").unwrap(),
        TradingDays::new([Weekday::Sunday]).unwrap(),
        time(2, 30),
        time(4, 0),
        SessionEndDay::SameDay,
        DstDisambiguation::Earlier,
    )
    .unwrap();
    let calendar = MarketCalendar::new([overnight, following]).unwrap();
    assert_eq!(
        calendar.resolve_on(2024, 3, 9),
        Err(MarketCalendarResolutionError::OverlappingResolvedSessions),
    );
}
