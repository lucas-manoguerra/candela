//! Framework- and provider-independent domain concepts shared by Candela.
//!
//! This crate deliberately excludes UI frameworks, network clients, persistence
//! formats, and market-data provider implementations.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod instrument;
pub mod timeframe;
pub mod watchlist;

mod validation;
