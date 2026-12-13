//! Financial values, time coordinates, and market-data domain models.

mod aggregation;
mod bar;
mod bar_series;
mod bar_time;
mod decimal_value;
mod market_timestamp;
mod notional;
mod ohlc;
mod ohlcv;
mod ordered;
mod price;
mod stream_aggregation;
mod trade;
mod trade_event;
mod trade_ledger;
mod trade_projection;
mod trade_series;
mod volume;

pub use aggregation::{
    MarketTradeAggregationError, MarketTradeAggregator, OutOfSessionTradePolicy,
};
pub use bar::MarketBar;
pub use bar_series::{MarketBarSeries, MarketBarSeriesError, MarketBarUpdateOutcome};
pub use bar_time::{BarTime, BarTimeDomain};
pub use decimal_value::DecimalValueError;
pub use market_timestamp::{MarketTimestamp, MarketTimestampError, MarketTimestampParseError};
pub use notional::{Notional, NotionalError};
pub use ohlc::{Ohlc, OhlcError};
pub use ohlcv::Ohlcv;
pub use price::Price;
pub use stream_aggregation::{
    MarketTradeStreamAggregationError, MarketTradeStreamAggregator, MarketTradeStreamUpdate,
};
pub use trade::{MarketTrade, TradeSequence};
pub use trade_event::{
    ExternalTradeId, MarketTradeEvent, MarketTradeId, TradeIdentityError, TradeRevision,
    TradeSourceId, TradeSourceIdentity,
};
pub use trade_ledger::{
    MarketTradeLedger, MarketTradeLedgerDisposition, MarketTradeLedgerError,
    MarketTradeLedgerReplayError, MarketTradeLedgerUpdate,
};
pub use trade_projection::{
    MarketTradeProjection, MarketTradeProjectionError, MarketTradeProjectionReplayError,
    MarketTradeProjectionUpdate,
};
pub use trade_series::{MarketTradeSeries, MarketTradeSeriesError, MarketTradeUpdateOutcome};
pub use volume::{Volume, VolumeError};
