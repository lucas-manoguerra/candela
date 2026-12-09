//! Atomic application of normalized exchange instrument discovery snapshots.

use candela_domain::instrument::{
    Asset, CanonicalInstrument, InstrumentListing, InstrumentTradingRules, ListingStatusSnapshot,
    MarketCatalog, MarketCatalogError,
};
use thiserror::Error;

/// A provider-normalized instrument discovery record and its referenced asset metadata.
///
/// Provider wire formats, native IDs beyond the exchange listing symbol, transport state,
/// and authentication remain adapter concerns.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveredInstrument {
    assets: Vec<Asset>,
    instrument: CanonicalInstrument,
    listing: InstrumentListing,
    trading_rules: Option<InstrumentTradingRules>,
    listing_status: Option<ListingStatusSnapshot>,
}

impl DiscoveredInstrument {
    /// Creates one discovery record. Referential and product consistency are checked on apply.
    pub fn new(
        assets: Vec<Asset>,
        instrument: CanonicalInstrument,
        listing: InstrumentListing,
        trading_rules: Option<InstrumentTradingRules>,
    ) -> Self {
        Self {
            assets,
            instrument,
            listing,
            trading_rules,
            listing_status: None,
        }
    }

    /// Attaches an independent status observation for this exact listing.
    pub fn with_listing_status(mut self, snapshot: ListingStatusSnapshot) -> Self {
        self.listing_status = Some(snapshot);
        self
    }
}

/// A finite batch of normalized instrument discovery records.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarketDiscoveryBatch {
    instruments: Vec<DiscoveredInstrument>,
}

impl MarketDiscoveryBatch {
    /// Creates a batch in provider-supplied order.
    pub fn new(instruments: Vec<DiscoveredInstrument>) -> Self {
        Self { instruments }
    }

    /// Returns the number of discovery records in this batch.
    pub fn len(&self) -> usize {
        self.instruments.len()
    }

    /// Returns whether the batch contains no discovery records.
    pub fn is_empty(&self) -> bool {
        self.instruments.is_empty()
    }

    /// Applies the complete batch atomically to the in-memory market catalog.
    ///
    /// Exact replays are idempotent according to domain catalog semantics. If any record
    /// conflicts or references missing metadata, the original catalog remains unchanged.
    pub fn apply(
        self,
        catalog: &mut MarketCatalog,
    ) -> Result<DiscoveryApplyOutcome, DiscoveryApplyError> {
        let mut staged = catalog.clone();
        let mut outcome = DiscoveryApplyOutcome::default();

        for (record_index, discovered) in self.instruments.into_iter().enumerate() {
            if discovered
                .listing_status
                .as_ref()
                .is_some_and(|status| status.listing() != &discovered.listing)
            {
                return Err(DiscoveryApplyError::ListingStatusMismatch { record_index });
            }

            let result = (|| {
                for asset in discovered.assets {
                    outcome.assets_registered += usize::from(staged.register_asset(asset)?);
                }
                outcome.instruments_registered +=
                    usize::from(staged.register_instrument(discovered.instrument)?);
                let listing = discovered.listing;
                staged.add_listing(listing.clone())?;
                outcome.listings_processed += 1;
                if let Some(status) = discovered.listing_status {
                    outcome.listing_status_registered +=
                        usize::from(staged.append_listing_status(status)?);
                }
                if let Some(rules) = discovered.trading_rules {
                    outcome.trading_rules_registered +=
                        usize::from(staged.append_trading_rules(rules)?);
                }
                Ok::<(), MarketCatalogError>(())
            })();

            result.map_err(|source| DiscoveryApplyError::Domain {
                record_index,
                source,
            })?;
            outcome.records_processed += 1;
        }

        *catalog = staged;
        Ok(outcome)
    }
}

/// Counts the changes made by a successfully applied discovery batch.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DiscoveryApplyOutcome {
    /// Number of new asset identities registered.
    pub assets_registered: usize,
    /// Number of new canonical instruments registered.
    pub instruments_registered: usize,
    /// Number of discovery listings accepted, including exact listing replays.
    pub listings_processed: usize,
    /// Number of new trading-rules snapshots appended.
    pub trading_rules_registered: usize,
    /// Number of new listing-status observations appended.
    pub listing_status_registered: usize,
    /// Number of discovery records processed.
    pub records_processed: usize,
}

/// Failure applying a discovery batch. The catalog is unchanged on every error.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum DiscoveryApplyError {
    /// The domain catalog rejected an asset, instrument, listing, or rules snapshot.
    #[error("market discovery record {record_index} was rejected: {source}")]
    Domain {
        /// Zero-based index of the record that failed.
        record_index: usize,
        /// Underlying domain validation failure.
        #[source]
        source: MarketCatalogError,
    },
    /// A status observation targets a different listing than its discovery record.
    #[error("market discovery record {record_index} has a status snapshot for another listing")]
    ListingStatusMismatch {
        /// Zero-based index of the inconsistent discovery record.
        record_index: usize,
    },
}
