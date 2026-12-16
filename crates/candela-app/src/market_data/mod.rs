//! Application-owned market-data execution services.
//!
//! These services coordinate provider work without moving transport or financial
//! invariants into the UI layer.

pub mod bybit_discovery;
pub mod bybit_discovery_application;
pub mod bybit_worker;
pub mod reference_data;
pub(crate) mod status;

pub use reference_data::catalog_runtime;
