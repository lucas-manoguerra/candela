use super::{MarketCatalog, MarketCatalogError};
use crate::instrument::{InstrumentListing, ListingStatusCatalogError, ListingStatusSnapshot};

impl MarketCatalog {
    /// Appends an immutable status observation for an exact registered listing.
    /// Exact replays are idempotent; timestamps must advance for changed observations.
    pub fn append_listing_status(
        &mut self,
        snapshot: ListingStatusSnapshot,
    ) -> Result<bool, MarketCatalogError> {
        let listing = snapshot.listing();
        let registered = self
            .listings
            .find_listing(listing.exchange(), listing.symbol(), listing.product())
            .is_some_and(|existing| existing == listing);
        if !registered {
            return Err(ListingStatusCatalogError::UnknownListing.into());
        }
        self.listing_status.append(snapshot).map_err(Into::into)
    }

    /// Returns the latest status observation for an exact registered listing.
    pub fn current_listing_status(
        &self,
        listing: &InstrumentListing,
    ) -> Option<&ListingStatusSnapshot> {
        self.listing_status.current(listing)
    }

    /// Iterates over the immutable status history for an exact listing, oldest first.
    pub fn listing_status_history(
        &self,
        listing: &InstrumentListing,
    ) -> impl Iterator<Item = &ListingStatusSnapshot> {
        self.listing_status.history(listing)
    }

    /// Returns the number of listings with retained status history.
    pub fn listing_status_listing_count(&self) -> usize {
        self.listing_status.listing_count()
    }

    /// Returns the total number of retained status observations.
    pub fn listing_status_snapshot_count(&self) -> usize {
        self.listing_status.snapshot_count()
    }
}
