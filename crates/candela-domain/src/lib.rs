//! Framework-independent market and trading-session domain types.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod instrument;
pub mod market;
pub mod market_calendar;
pub mod market_data;
pub mod timeframe;
pub mod watchlist;

mod validation;
