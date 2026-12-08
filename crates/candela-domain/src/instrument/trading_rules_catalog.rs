//! Versioned exchange trading constraints for canonical instrument listings.

use std::collections::BTreeMap;

use thiserror::Error;

use super::{InstrumentListing, InstrumentTradingRules};

/// Errors returned when a rules snapshot is added to the market catalog.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum TradingRulesCatalogError {
    /// Rules reference a listing that is not registered in the market catalog.
    #[error("trading rules reference an unknown exchange listing")]
    UnknownListing,
    /// A revision was reused with different content.
    #[error("trading rules revision {0} conflicts with the stored snapshot")]
    RevisionConflict(u64),
    /// A revision must be greater than the current revision.
    #[error("trading rules revision {incoming} is not newer than current revision {current}")]
    StaleRevision {
        /// Latest revision already stored for the listing.
        current: u64,
        /// Older revision that was rejected.
        incoming: u64,
    },
    /// A newer revision cannot have an earlier observation timestamp.
    #[error("trading rules observation timestamp moved backwards")]
    ObservationTimeRegression,
}

/// Internal immutable history of rules snapshots, keyed by exact exchange listing.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct TradingRulesCatalog {
    snapshots: BTreeMap<InstrumentListing, Vec<InstrumentTradingRules>>,
}

impl TradingRulesCatalog {
    pub(crate) fn append(
        &mut self,
        snapshot: InstrumentTradingRules,
    ) -> Result<bool, TradingRulesCatalogError> {
        let listing = snapshot.listing().clone();
        let history = self.snapshots.entry(listing).or_default();
        if let Some(existing) = history
            .iter()
            .find(|existing| existing.revision() == snapshot.revision())
        {
            return if existing == &snapshot {
                Ok(false)
            } else {
                Err(TradingRulesCatalogError::RevisionConflict(
                    snapshot.revision().get(),
                ))
            };
        }

        if let Some(current) = history.last() {
            let current_revision = current.revision();
            let incoming_revision = snapshot.revision();
            if incoming_revision < current_revision {
                return Err(TradingRulesCatalogError::StaleRevision {
                    current: current_revision.get(),
                    incoming: incoming_revision.get(),
                });
            }
            if snapshot.observed_at() < current.observed_at() {
                return Err(TradingRulesCatalogError::ObservationTimeRegression);
            }
        }

        history.push(snapshot);
        Ok(true)
    }

    pub(crate) fn current(&self, listing: &InstrumentListing) -> Option<&InstrumentTradingRules> {
        self.snapshots
            .get(listing)
            .and_then(|history| history.last())
    }

    pub(crate) fn history(
        &self,
        listing: &InstrumentListing,
    ) -> impl Iterator<Item = &InstrumentTradingRules> {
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
