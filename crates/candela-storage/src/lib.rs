//! Durable infrastructure adapters for Candela's framework-independent domain.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod error;
mod event_codec;
mod persistent_projection;
mod sqlite_store;

pub use error::StorageError;
pub use persistent_projection::SqliteMarketTradeProjection;
