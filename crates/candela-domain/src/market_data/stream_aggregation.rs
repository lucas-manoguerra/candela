use std::cmp::Ordering;

use thiserror::Error;

use crate::{
    instrument::InstrumentId,
    market_calendar::{MarketCalendar, MarketCalendarResolutionError},
    market_data::{BarTime, MarketBar, MarketTimestamp, MarketTrade, OhlcError, TradeSequence},
    timeframe::FixedInterval,
};

use super::OutOfSessionTradePolicy;
use super::aggregation::{BarAccumulator, fixed_bar_time};

/// Stateful append-only aggregation of one instrument's fixed-interval trade stream.
///
/// The aggregator retains at most one open bar. Consumers own snapshots and finalized
/// bars returned by the API. Calendar intervals and historical corrections are not
/// supported by this initial streaming contract.
pub struct MarketTradeStreamAggregator<'a> {
    calendar: &'a MarketCalendar,
    instrument_id: InstrumentId,
    interval: FixedInterval,
    out_of_session: OutOfSessionTradePolicy,
    last_trade_key: Option<(MarketTimestamp, TradeSequence)>,
    watermark: Option<MarketTimestamp>,
    current: Option<OpenBar>,
}

#[derive(Clone, Copy)]
struct OpenBar {
    accumulator: BarAccumulator,
    session_start: i128,
    bucket_start: i128,
    end_exclusive: i128,
}

impl<'a> MarketTradeStreamAggregator<'a> {
    /// Creates a stream aggregator for one instrument and fixed elapsed interval.
    pub fn new(
        calendar: &'a MarketCalendar,
        instrument_id: InstrumentId,
        interval: FixedInterval,
        out_of_session: OutOfSessionTradePolicy,
    ) -> Self {
        Self {
            calendar,
            instrument_id,
            interval,
            out_of_session,
            last_trade_key: None,
            watermark: None,
            current: None,
        }
    }

    /// Applies the next ordered trade and returns any completed bar plus the current snapshot.
    ///
    /// The input key must be strictly greater than the preceding accepted key. A trade
    /// older than the latest watermark is rejected. Errors leave the stream state unchanged.
    pub fn push_trade(
        &mut self,
        trade: MarketTrade,
    ) -> Result<MarketTradeStreamUpdate, MarketTradeStreamAggregationError> {
        let key = (trade.timestamp(), trade.sequence());
        if let Some(previous) = self.last_trade_key {
            if compare_trade_keys(key, previous) != Ordering::Greater {
                return Err(MarketTradeStreamAggregationError::OutOfOrderTrade {
                    previous_timestamp: previous.0,
                    previous_sequence: previous.1,
                    timestamp: key.0,
                    sequence: key.1,
                });
            }
        }
        if let Some(watermark) = self.watermark {
            if trade.timestamp() < watermark {
                return Err(MarketTradeStreamAggregationError::LateTrade {
                    timestamp: trade.timestamp(),
                    watermark,
                });
            }
        }

        let session = match self.calendar.session_containing(trade.timestamp())? {
            Some(session) => session,
            None if self.out_of_session == OutOfSessionTradePolicy::Ignore => {
                self.last_trade_key = Some(key);
                return Ok(MarketTradeStreamUpdate {
                    ignored: true,
                    ..MarketTradeStreamUpdate::default()
                });
            }
            None => {
                return Err(MarketTradeStreamAggregationError::OutOfSessionTrade {
                    timestamp: trade.timestamp(),
                });
            }
        };

        let bar_time = fixed_bar_time(self.interval, session, trade.timestamp())?;
        let bucket_start = match bar_time {
            BarTime::UtcTimestamp(timestamp) => timestamp.as_unix_nanoseconds(),
            BarTime::TradingDate(_) => {
                return Err(MarketTradeStreamAggregationError::NonMonotonicBarTime);
            }
        };
        let interval_ns = i128::try_from(self.interval.duration().as_nanos())
            .map_err(|_| MarketTradeStreamAggregationError::ArithmeticOverflow)?;
        let nominal_end = bucket_start
            .checked_add(interval_ns)
            .ok_or(MarketTradeStreamAggregationError::ArithmeticOverflow)?;
        let end_exclusive = nominal_end.min(session.end_unix_nanoseconds());
        let session_start = session.start_unix_nanoseconds();

        let previous_open = self.current.take();
        let finalized = match previous_open {
            Some(mut current)
                if current.session_start == session_start
                    && current.bucket_start == bucket_start =>
            {
                let previous = current;
                if !current.accumulator.push(trade) {
                    self.current = Some(previous);
                    return Err(MarketTradeStreamAggregationError::VolumeOverflow {
                        timestamp: trade.timestamp(),
                    });
                }
                let snapshot = match current.accumulator.finish() {
                    Ok(snapshot) => snapshot,
                    Err(error) => {
                        self.current = Some(previous);
                        return Err(error.into());
                    }
                };
                self.current = Some(current);
                self.last_trade_key = Some(key);
                return Ok(MarketTradeStreamUpdate {
                    finalized: None,
                    current: Some(snapshot),
                    ignored: false,
                });
            }
            Some(current) => {
                if bucket_start <= current.bucket_start {
                    self.current = Some(current);
                    return Err(MarketTradeStreamAggregationError::NonMonotonicBarTime);
                }
                match current.accumulator.finish() {
                    Ok(bar) => Some(bar),
                    Err(error) => {
                        self.current = Some(current);
                        return Err(error.into());
                    }
                }
            }
            None => None,
        };

        let accumulator = BarAccumulator::new(bar_time, trade);
        let snapshot = match accumulator.finish() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.current = previous_open;
                return Err(error.into());
            }
        };
        self.current = Some(OpenBar {
            accumulator,
            session_start,
            bucket_start,
            end_exclusive,
        });
        self.last_trade_key = Some(key);

        Ok(MarketTradeStreamUpdate {
            finalized,
            current: Some(snapshot),
            ignored: false,
        })
    }

    /// Advances the event-time completeness watermark and finalizes an eligible open bar.
    ///
    /// A bar is complete when its effective exclusive end is less than or equal to
    /// the watermark. Equal watermarks are idempotent; regressions are rejected.
    pub fn advance_watermark(
        &mut self,
        watermark: MarketTimestamp,
    ) -> Result<Option<MarketBar>, MarketTradeStreamAggregationError> {
        if let Some(previous) = self.watermark {
            if watermark < previous {
                return Err(MarketTradeStreamAggregationError::WatermarkRegression {
                    previous,
                    next: watermark,
                });
            }
        }
        let should_finalize = self
            .current
            .is_some_and(|current| watermark.as_unix_nanoseconds() >= current.end_exclusive);
        if should_finalize {
            if let Some(current) = self.current {
                let finalized = current.accumulator.finish()?;
                self.current = None;
                self.watermark = Some(watermark);
                return Ok(Some(finalized));
            }
        }
        self.watermark = Some(watermark);
        Ok(None)
    }

    /// Explicitly closes the source stream and emits its remaining open bar, if any.
    pub fn finish(mut self) -> Result<Option<MarketBar>, MarketTradeStreamAggregationError> {
        self.current
            .take()
            .map(|current| current.accumulator.finish().map_err(Into::into))
            .transpose()
    }

    /// Returns the stable instrument identity owned by this stream.
    pub fn instrument_id(&self) -> &InstrumentId {
        &self.instrument_id
    }

    /// Returns the currently open bar snapshot, if one exists.
    pub fn current_bar(&self) -> Result<Option<MarketBar>, MarketTradeStreamAggregationError> {
        self.current
            .map(|current| current.accumulator.finish().map_err(Into::into))
            .transpose()
    }

    /// Returns the latest accepted event-time watermark, if one has been supplied.
    pub const fn watermark(&self) -> Option<MarketTimestamp> {
        self.watermark
    }
}

fn compare_trade_keys(
    left: (MarketTimestamp, TradeSequence),
    right: (MarketTimestamp, TradeSequence),
) -> Ordering {
    left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1))
}

/// Snapshot emitted after applying one stream operation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MarketTradeStreamUpdate {
    finalized: Option<MarketBar>,
    current: Option<MarketBar>,
    ignored: bool,
}

impl MarketTradeStreamUpdate {
    /// Returns the previous bar finalized by this operation, if any.
    pub const fn finalized(self) -> Option<MarketBar> {
        self.finalized
    }

    /// Returns the current open-bar snapshot after this operation, if any.
    pub const fn current(self) -> Option<MarketBar> {
        self.current
    }

    /// Returns whether the accepted source trade was excluded by the out-of-session policy.
    pub const fn was_ignored(self) -> bool {
        self.ignored
    }
}

/// Error returned when a live trade stream violates its ordering or aggregation contract.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum MarketTradeStreamAggregationError {
    /// A trade is outside every configured session.
    #[error("trade at {timestamp} is outside every market session")]
    OutOfSessionTrade {
        /// Absolute UTC execution timestamp outside the configured schedule.
        timestamp: MarketTimestamp,
    },
    /// The incoming trade key is not strictly greater than the previous accepted key.
    #[error(
        "trade key ({timestamp}, {sequence:?}) is not after ({previous_timestamp}, {previous_sequence:?})"
    )]
    OutOfOrderTrade {
        /// Timestamp of the last accepted trade.
        previous_timestamp: MarketTimestamp,
        /// Sequence of the last accepted trade.
        previous_sequence: TradeSequence,
        /// Timestamp of the rejected trade.
        timestamp: MarketTimestamp,
        /// Sequence of the rejected trade.
        sequence: TradeSequence,
    },
    /// The trade predates the stream's event-time completeness watermark.
    #[error("trade at {timestamp} is older than watermark {watermark}")]
    LateTrade {
        /// Timestamp of the rejected trade.
        timestamp: MarketTimestamp,
        /// Latest event-time completeness watermark.
        watermark: MarketTimestamp,
    },
    /// The supplied watermark is earlier than the previously accepted watermark.
    #[error("watermark {next} is earlier than previous watermark {previous}")]
    WatermarkRegression {
        /// Previously accepted watermark.
        previous: MarketTimestamp,
        /// Rejected earlier watermark.
        next: MarketTimestamp,
    },
    /// Exact decimal volume addition exceeded the supported range.
    #[error("aggregated volume overflow at trade {timestamp}")]
    VolumeOverflow {
        /// Timestamp of the trade whose volume could not be added exactly.
        timestamp: MarketTimestamp,
    },
    /// Fixed interval boundary arithmetic exceeded the supported integer range.
    #[error("fixed interval bucket arithmetic overflowed")]
    ArithmeticOverflow,
    /// Derived bar coordinates did not preserve the source trade order.
    #[error("aggregated bar coordinates are not strictly increasing")]
    NonMonotonicBarTime,
    /// Fixed bucket boundary calculation failed.
    #[error(transparent)]
    Aggregation(#[from] super::MarketTradeAggregationError),
    /// Market-calendar session resolution failed.
    #[error(transparent)]
    Calendar(#[from] MarketCalendarResolutionError),
    /// Constructed OHLC values violated their price invariants.
    #[error(transparent)]
    Ohlc(#[from] OhlcError),
}
