//! Immutable, timestamped trading-status observations for exchange listings.

use crate::market_data::MarketTimestamp;

use super::{InstrumentListing, TradingStatus};

/// An immutable observation of one listing's normalized trading status.
///
/// Status observations are independent of trading-rule snapshots: a provider may
/// expose lifecycle state even when its precision metadata cannot form generic rules.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListingStatusSnapshot {
    listing: InstrumentListing,
    observed_at: MarketTimestamp,
    status: TradingStatus,
}

impl ListingStatusSnapshot {
    /// Creates a status observation for an exact exchange listing.
    pub const fn new(
        listing: InstrumentListing,
        observed_at: MarketTimestamp,
        status: TradingStatus,
    ) -> Self {
        Self {
            listing,
            observed_at,
            status,
        }
    }

    /// Returns the exact listing this observation applies to.
    pub const fn listing(&self) -> &InstrumentListing {
        &self.listing
    }

    /// Returns when Candela observed this status.
    pub const fn observed_at(&self) -> MarketTimestamp {
        self.observed_at
    }

    /// Returns the normalized trading status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
}
