//! Provider-neutral ingestion boundaries and exchange-specific metadata normalizers.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod market_discovery;
pub mod providers;

pub use market_discovery::{
    DiscoveredInstrument, DiscoveryApplyError, DiscoveryApplyOutcome, MarketDiscoveryBatch,
};
pub use providers::binance::spot::{
    BinanceLotSizeFilter, BinanceNotionalFilter, BinanceNotionalFilterKind, BinancePriceFilter,
    BinanceSpotExchangeInfo, BinanceSpotInstrument, BinanceSpotParseError,
};
