use std::time::Duration;

use candela_domain::timeframe::{
    CalendarInterval, CalendarUnit, FixedInterval, Timeframe, TimeframeError,
};

#[test]
fn fixed_timeframes_preserve_exact_elapsed_duration() {
    let duration = Duration::from_nanos(1_500_000_001);
    let timeframe = Timeframe::fixed(duration).unwrap();

    assert_eq!(timeframe.as_fixed().unwrap().duration(), duration);
    assert!(timeframe.as_calendar().is_none());
}

#[test]
fn fixed_timeframes_reject_zero_duration() {
    assert_eq!(
        FixedInterval::new(Duration::ZERO),
        Err(TimeframeError::ZeroFixedDuration)
    );
    assert_eq!(
        Timeframe::fixed(Duration::ZERO),
        Err(TimeframeError::ZeroFixedDuration)
    );
}

#[test]
fn fixed_timeframes_accept_subsecond_intervals() {
    let interval = FixedInterval::new(Duration::from_millis(250)).unwrap();

    assert_eq!(interval.duration(), Duration::from_millis(250));
}

#[test]
fn calendar_timeframes_preserve_multiplier_and_unit() {
    let timeframe = Timeframe::calendar(3, CalendarUnit::Month).unwrap();
    let interval = timeframe.as_calendar().unwrap();

    assert_eq!(interval.count(), 3);
    assert_eq!(interval.unit(), CalendarUnit::Month);
    assert!(timeframe.as_fixed().is_none());
}

#[test]
fn calendar_timeframes_reject_zero_multiplier() {
    assert_eq!(
        CalendarInterval::new(0, CalendarUnit::Week),
        Err(TimeframeError::ZeroCalendarCount)
    );
    assert_eq!(
        Timeframe::calendar(0, CalendarUnit::Week),
        Err(TimeframeError::ZeroCalendarCount)
    );
}

#[test]
fn calendar_units_remain_distinct_even_when_their_multipliers_match() {
    let one_month = CalendarInterval::new(1, CalendarUnit::Month).unwrap();
    let one_quarter = CalendarInterval::new(1, CalendarUnit::Quarter).unwrap();
    let one_year = CalendarInterval::new(1, CalendarUnit::Year).unwrap();

    assert_ne!(one_month, one_quarter);
    assert_ne!(one_quarter, one_year);
}

#[test]
fn calendar_interval_does_not_assume_a_fixed_number_of_seconds() {
    let one_month = CalendarInterval::new(1, CalendarUnit::Month).unwrap();
    let one_day = CalendarInterval::new(1, CalendarUnit::Day).unwrap();

    assert_ne!(one_month, one_day);
    assert_eq!(one_month.count(), 1);
    assert_eq!(one_month.unit(), CalendarUnit::Month);
}

#[test]
fn timeframes_keep_fixed_and_calendar_domains_separate() {
    let fixed = Timeframe::fixed(Duration::from_secs(86_400)).unwrap();
    let calendar = Timeframe::calendar(1, CalendarUnit::Day).unwrap();

    assert_ne!(fixed, calendar);
}
