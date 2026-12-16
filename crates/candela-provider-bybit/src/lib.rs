//! Isolated Bybit public REST transport adapters.
//!
//! Blocking requests must be dispatched from a bounded background worker and must never
//! execute on the GPUI/UI thread.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod client;
mod config;
mod error;

pub use client::BybitInverseRestClient;
pub use config::{BybitRestClientConfig, BybitRestClientConfigError};
pub use error::{BybitRestBodyError, BybitRestError, BybitRestTransportError};
