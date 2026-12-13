//! Timestamp-ordered status history for exact exchange listings.

use std::collections::BTreeMap;

use thiserror::Error;

use super::{InstrumentListing, ListingStatusSnapshot};

/// Errors returned when a listing status observation is appended.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ListingStatusCatalogError {
    /// The status observation references a listing not registered in the market catalog.
    #[error("listing status references an unknown exchange listing")]
    UnknownListing,
    /// An observation reused a timestamp with different status content.
    #[error("listing status observation conflicts at the same timestamp")]
    ObservationConflict,
    /// An observation predates the latest status already retained for the listing.
    #[error("listing status observation timestamp moved backwards")]
    StaleObservation,
}

/// Internal immutable status history, keyed by exact exchange listing.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ListingStatusCatalog {
    snapshots: BTreeMap<InstrumentListing, Vec<ListingStatusSnapshot>>,
}

impl ListingStatusCatalog {
    pub(crate) fn append(
        &mut self,
        snapshot: ListingStatusSnapshot,
    ) -> Result<bool, ListingStatusCatalogError> {
        let history = self
            .snapshots
            .entry(snapshot.listing().clone())
            .or_default();

        if let Some(current) = history.last() {
            if snapshot.observed_at() == current.observed_at() {
                return if snapshot == *current {
                    Ok(false)
                } else {
                    Err(ListingStatusCatalogError::ObservationConflict)
                };
            }
            if snapshot.observed_at() < current.observed_at() {
                return Err(ListingStatusCatalogError::StaleObservation);
            }
        }

        history.push(snapshot);
        Ok(true)
    }

    pub(crate) fn current(&self, listing: &InstrumentListing) -> Option<&ListingStatusSnapshot> {
        self.snapshots
            .get(listing)
            .and_then(|history| history.last())
    }

    pub(crate) fn history(
        &self,
        listing: &InstrumentListing,
    ) -> impl Iterator<Item = &ListingStatusSnapshot> {
        self.snapshots
            .get(listing)
            .into_iter()
            .flat_map(|history| history.iter())
    }

    pub(crate) fn listing_count(&self) -> usize {
        self.snapshots.len()
    }

    pub(crate) fn snapshot_count(&self) -> usize {
        self.snapshots.values().map(Vec::len).sum()
    }
}
