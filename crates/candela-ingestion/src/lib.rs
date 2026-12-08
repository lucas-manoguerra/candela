//! Provider-neutral ingestion boundaries and deterministic market discovery coordination.
//!
//! Provider transports and payload normalizers are intentionally not part of this crate's
//! initial implementation. They will submit validated domain snapshots through this boundary.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod market_discovery;

pub use market_discovery::{
    DiscoveredInstrument, DiscoveryApplyError, DiscoveryApplyOutcome, MarketDiscoveryBatch,
};
