use candela_domain::{
    market_calendar::{
        DstDisambiguation, LocalTime, MarketCalendar, MarketDateOverride, SessionEndDay,
        SessionTemplate, TimeZoneId, TradingDate, TradingDays, Weekday,
    },
    timeframe::{CalendarInterval, CalendarUnit},
};

fn calendar() -> MarketCalendar {
    let timezone = TimeZoneId::new("America/New_York").unwrap();
    let days = TradingDays::new([Weekday::Monday]).unwrap();
    let session = SessionTemplate::new(
        timezone,
        days,
        LocalTime::new(9, 30, 0).unwrap(),
        LocalTime::new(16, 0, 0).unwrap(),
        SessionEndDay::SameDay,
        DstDisambiguation::Reject,
    )
    .unwrap();
    MarketCalendar::new([session]).unwrap()
}

fn date(year: i32, month: u8, day: u8) -> TradingDate {
    TradingDate::new(year, month, day).unwrap()
}

fn period(unit: CalendarUnit, count: u32, on: TradingDate) -> (TradingDate, TradingDate) {
    let interval = CalendarInterval::new(count, unit).unwrap();
    let value = calendar().period_containing(interval, on).unwrap();
    (value.start_date(), value.end_date_exclusive())
}

#[test]
fn daily_periods_use_epoch_aligned_civil_days() {
    assert_eq!(
        period(CalendarUnit::Day, 1, date(2024, 2, 29)),
        (date(2024, 2, 29), date(2024, 3, 1))
    );
    assert_eq!(
        period(CalendarUnit::Day, 3, date(1970, 1, 4)),
        (date(1970, 1, 4), date(1970, 1, 7))
    );
    assert_eq!(
        period(CalendarUnit::Day, 3, date(1969, 12, 31)),
        (date(1969, 12, 29), date(1970, 1, 1))
    );
}

#[test]
fn weekly_periods_are_iso_monday_aligned() {
    assert_eq!(
        period(CalendarUnit::Week, 1, date(2024, 1, 7)),
        (date(2024, 1, 1), date(2024, 1, 8))
    );
    assert_eq!(
        period(CalendarUnit::Week, 2, date(2024, 1, 14)),
        (date(2024, 1, 8), date(2024, 1, 22))
    );
    assert_eq!(
        period(CalendarUnit::Week, 2, date(1969, 12, 28)),
        (date(1969, 12, 22), date(1970, 1, 5))
    );
}

#[test]
fn monthly_and_quarterly_periods_use_fixed_calendar_anchors() {
    assert_eq!(
        period(CalendarUnit::Month, 1, date(2024, 2, 29)),
        (date(2024, 2, 1), date(2024, 3, 1))
    );
    assert_eq!(
        period(CalendarUnit::Month, 3, date(2024, 4, 15)),
        (date(2024, 4, 1), date(2024, 7, 1))
    );
    assert_eq!(
        period(CalendarUnit::Quarter, 1, date(2024, 5, 10)),
        (date(2024, 4, 1), date(2024, 7, 1))
    );
    assert_eq!(
        period(CalendarUnit::Quarter, 2, date(2024, 8, 10)),
        (date(2024, 7, 1), date(2025, 1, 1))
    );
}

#[test]
fn yearly_periods_use_epoch_aligned_years() {
    assert_eq!(
        period(CalendarUnit::Year, 1, date(2024, 12, 31)),
        (date(2024, 1, 1), date(2025, 1, 1))
    );
    assert_eq!(
        period(CalendarUnit::Year, 5, date(2024, 7, 1)),
        (date(2020, 1, 1), date(2025, 1, 1))
    );
}

#[test]
fn period_alignment_is_independent_of_weekly_sessions_and_date_overrides() {
    let market = calendar()
        .with_date_overrides([MarketDateOverride::closed(date(2024, 5, 15))])
        .unwrap();
    let interval = CalendarInterval::new(1, CalendarUnit::Month).unwrap();
    let first = market
        .period_containing(interval, date(2024, 5, 1))
        .unwrap();
    let second = market
        .period_containing(interval, date(2024, 5, 31))
        .unwrap();
    assert_eq!(first, second);
}

#[test]
fn periods_report_typed_errors_when_exclusive_boundary_exceeds_supported_dates() {
    use candela_domain::market_calendar::TradingPeriodError;

    let market = calendar();
    let interval = CalendarInterval::new(1, CalendarUnit::Day).unwrap();
    assert_eq!(
        market.period_containing(interval, date(9999, 12, 31)),
        Err(TradingPeriodError::DateOutOfRange),
    );
}

#[test]
fn trading_period_dates_iterate_lazily_over_the_half_open_range() {
    let market = calendar();
    let interval = CalendarInterval::new(1, CalendarUnit::Month).unwrap();
    let february = market
        .period_containing(interval, date(2024, 2, 29))
        .unwrap();
    let dates: Vec<_> = february.dates().collect();

    assert_eq!(dates.len(), 29);
    assert_eq!(dates.first(), Some(&date(2024, 2, 1)));
    assert_eq!(dates.last(), Some(&date(2024, 2, 29)));
}

#[test]
fn trading_period_date_iterator_excludes_end_and_is_fused() {
    let market = calendar();
    let interval = CalendarInterval::new(1, CalendarUnit::Day).unwrap();
    let period = market
        .period_containing(interval, date(2024, 3, 1))
        .unwrap();
    let mut dates = period.dates();

    assert_eq!(dates.next(), Some(date(2024, 3, 1)));
    assert_eq!(dates.next(), None);
    assert_eq!(dates.next(), None);
}
