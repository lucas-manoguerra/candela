use std::cmp::Ordering;

use thiserror::Error;

use crate::{
    market_calendar::{MarketCalendar, MarketCalendarResolutionError, TradingPeriodError},
    market_data::{
        BarTime, MarketBar, MarketBarSeries, MarketBarSeriesError, MarketTimestamp,
        MarketTimestampError, MarketTrade, MarketTradeSeries, Ohlc, OhlcError, Ohlcv, Price,
        Volume,
    },
    timeframe::{FixedInterval, Timeframe},
};

/// Policy applied when a trade does not belong to a configured market session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutOfSessionTradePolicy {
    /// Reject aggregation at the first trade outside every configured session.
    Reject,
    /// Explicitly exclude trades outside configured sessions.
    Ignore,
}

/// Deterministic batch aggregation of raw trades into session-aware OHLCV bars.
///
/// The aggregator borrows one market calendar and never mutates the calendar or
/// source trade series. Fixed intervals are aligned independently to each
/// resolved session start; calendar intervals use the session's trading date.
pub struct MarketTradeAggregator<'a> {
    calendar: &'a MarketCalendar,
}

impl<'a> MarketTradeAggregator<'a> {
    /// Creates an aggregator using the supplied market calendar.
    pub const fn new(calendar: &'a MarketCalendar) -> Self {
        Self { calendar }
    }

    /// Aggregates all trades, rejecting any trade outside a configured session.
    pub fn aggregate(
        &self,
        trades: &MarketTradeSeries,
        timeframe: Timeframe,
    ) -> Result<MarketBarSeries, MarketTradeAggregationError> {
        self.aggregate_with_policy(trades, timeframe, OutOfSessionTradePolicy::Reject)
    }

    /// Aggregates trades using an explicit out-of-session policy.
    ///
    /// `Ignore` is an opt-in data exclusion policy. The default [`Self::aggregate`]
    /// rejects out-of-session observations instead of silently dropping them.
    pub fn aggregate_with_policy(
        &self,
        trades: &MarketTradeSeries,
        timeframe: Timeframe,
        out_of_session: OutOfSessionTradePolicy,
    ) -> Result<MarketBarSeries, MarketTradeAggregationError> {
        let mut bars = Vec::new();
        let mut current: Option<BarAccumulator> = None;

        for (trade_index, trade) in trades.trades().iter().copied().enumerate() {
            let session = match self.calendar.session_containing(trade.timestamp())? {
                Some(session) => session,
                None if out_of_session == OutOfSessionTradePolicy::Ignore => continue,
                None => {
                    return Err(MarketTradeAggregationError::OutOfSessionTrade {
                        trade_index,
                        timestamp: trade.timestamp(),
                    });
                }
            };

            let bar_time = match timeframe {
                Timeframe::Fixed(interval) => fixed_bar_time(interval, session, trade.timestamp())?,
                Timeframe::Calendar(interval) => {
                    let period = self
                        .calendar
                        .period_containing(interval, session.trading_date())?;
                    BarTime::TradingDate(period.start_date())
                }
            };

            match current.take() {
                Some(mut accumulator) => match bar_time.cmp_same_domain(accumulator.time) {
                    Some(Ordering::Equal) => {
                        if !accumulator.push(trade) {
                            return Err(MarketTradeAggregationError::VolumeOverflow {
                                trade_index,
                            });
                        }
                        current = Some(accumulator);
                    }
                    Some(Ordering::Greater) => {
                        bars.push(accumulator.finish()?);
                        current = Some(BarAccumulator::new(bar_time, trade));
                    }
                    Some(Ordering::Less) | None => {
                        return Err(MarketTradeAggregationError::NonMonotonicBarTime);
                    }
                },
                None => current = Some(BarAccumulator::new(bar_time, trade)),
            }
        }

        if let Some(accumulator) = current {
            bars.push(accumulator.finish()?);
        }

        MarketBarSeries::from_bars(trades.instrument_id().clone(), timeframe, bars)
            .map_err(Into::into)
    }
}

pub(super) fn fixed_bar_time(
    interval: FixedInterval,
    session: crate::market_calendar::ResolvedSession,
    timestamp: MarketTimestamp,
) -> Result<BarTime, MarketTradeAggregationError> {
    let interval_ns = i128::try_from(interval.duration().as_nanos())
        .map_err(|_| MarketTradeAggregationError::ArithmeticOverflow)?;
    let elapsed_ns = timestamp
        .as_unix_nanoseconds()
        .checked_sub(session.start_unix_nanoseconds())
        .ok_or(MarketTradeAggregationError::ArithmeticOverflow)?;
    let bucket_offset = elapsed_ns
        .div_euclid(interval_ns)
        .checked_mul(interval_ns)
        .ok_or(MarketTradeAggregationError::ArithmeticOverflow)?;
    let bucket_start = session
        .start_unix_nanoseconds()
        .checked_add(bucket_offset)
        .ok_or(MarketTradeAggregationError::ArithmeticOverflow)?;

    Ok(BarTime::UtcTimestamp(
        MarketTimestamp::from_unix_nanoseconds(bucket_start)?,
    ))
}

#[derive(Clone, Copy)]
pub(super) struct BarAccumulator {
    time: BarTime,
    open: Price,
    high: Price,
    low: Price,
    close: Price,
    volume: Volume,
}

impl BarAccumulator {
    pub(super) fn new(time: BarTime, trade: MarketTrade) -> Self {
        Self {
            time,
            open: trade.price(),
            high: trade.price(),
            low: trade.price(),
            close: trade.price(),
            volume: trade.volume(),
        }
    }

    pub(super) fn push(&mut self, trade: MarketTrade) -> bool {
        let Some(volume) = self.volume.checked_add(trade.volume()) else {
            return false;
        };
        self.high = self.high.max(trade.price());
        self.low = self.low.min(trade.price());
        self.close = trade.price();
        self.volume = volume;
        true
    }

    pub(super) fn finish(self) -> Result<MarketBar, OhlcError> {
        let ohlc = Ohlc::new(self.open, self.high, self.low, self.close)?;
        Ok(MarketBar::new(self.time, Ohlcv::new(ohlc, self.volume)))
    }
}

/// Error returned when raw trades cannot be converted into a valid bar series.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum MarketTradeAggregationError {
    /// A trade is outside every configured market session.
    #[error("trade at {timestamp} (series index {trade_index}) is outside every market session")]
    OutOfSessionTrade {
        /// Zero-based position of the trade in its source series.
        trade_index: usize,
        /// Absolute UTC execution timestamp.
        timestamp: MarketTimestamp,
    },
    /// Adding a trade volume exceeded the supported exact decimal range.
    #[error("aggregated volume overflow at trade index {trade_index}")]
    VolumeOverflow {
        /// Zero-based position of the trade whose volume caused overflow.
        trade_index: usize,
    },
    /// Derived bar coordinates did not preserve the source trade order.
    #[error("aggregated bar coordinates are not strictly increasing")]
    NonMonotonicBarTime,
    /// An exact time-boundary calculation exceeded the supported integer range.
    #[error("fixed interval bucket arithmetic overflowed")]
    ArithmeticOverflow,
    /// Market-calendar session resolution failed.
    #[error(transparent)]
    Calendar(#[from] MarketCalendarResolutionError),
    /// Calendar timeframe alignment failed.
    #[error(transparent)]
    Period(#[from] TradingPeriodError),
    /// A derived UTC bar timestamp is outside the supported range.
    #[error(transparent)]
    Timestamp(#[from] MarketTimestampError),
    /// Constructed OHLC values violated their price invariants.
    #[error(transparent)]
    Ohlc(#[from] OhlcError),
    /// The resulting bars violated the destination series contract.
    #[error(transparent)]
    Series(#[from] MarketBarSeriesError),
}
