//! In-memory catalog of canonical instrument identities and exchange listings.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::market::{Exchange, MarketProduct};

use super::{InstrumentId, InstrumentListing, Symbol};

/// Errors returned when an exchange listing is added to a catalog.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ListingCatalogError {
    /// The listing references an instrument that has not been registered.
    #[error("instrument `{0}` is not registered in the listing catalog")]
    UnknownInstrument(InstrumentId),
    /// The exchange, symbol, and product are already assigned to another instrument.
    #[error("listing key is already assigned to instrument `{0}`")]
    ListingConflict(InstrumentId),
}

/// In-memory registry of canonical instrument IDs and their exchange listings.
///
/// The catalog does not resolve symbols heuristically or persist state. Its key
/// is the exact tuple `(exchange, symbol, normalized product)`; provider-native
/// IDs and historical listing lifecycle belong to adapter and persistence layers.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ListingCatalog {
    instruments: BTreeSet<InstrumentId>,
    listings: BTreeMap<ListingKey, InstrumentListing>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ListingKey {
    exchange: Exchange,
    symbol: Symbol,
    product: MarketProduct,
}

impl ListingKey {
    fn from_listing(listing: &InstrumentListing) -> Self {
        Self {
            exchange: listing.exchange(),
            symbol: listing.symbol().clone(),
            product: listing.product().clone(),
        }
    }

    fn new(exchange: Exchange, symbol: &Symbol, product: &MarketProduct) -> Self {
        Self {
            exchange,
            symbol: symbol.clone(),
            product: product.clone(),
        }
    }
}

impl ListingCatalog {
    /// Creates an empty catalog.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a canonical identity, returning `true` only when newly inserted.
    pub fn register_instrument(&mut self, instrument_id: InstrumentId) -> bool {
        self.instruments.insert(instrument_id)
    }

    /// Returns whether a canonical identity is registered.
    pub fn contains_instrument(&self, instrument_id: &InstrumentId) -> bool {
        self.instruments.contains(instrument_id)
    }

    /// Adds an exchange listing.
    ///
    /// Repeating an identical mapping is idempotent. Reusing its exchange,
    /// symbol, and product key for another canonical instrument is rejected.
    pub fn add_listing(&mut self, listing: InstrumentListing) -> Result<(), ListingCatalogError> {
        let instrument_id = listing.instrument_id().clone();
        if !self.contains_instrument(&instrument_id) {
            return Err(ListingCatalogError::UnknownInstrument(instrument_id));
        }

        let key = ListingKey::from_listing(&listing);
        if let Some(existing) = self.listings.get(&key) {
            if existing.instrument_id() == &instrument_id {
                return Ok(());
            }
            return Err(ListingCatalogError::ListingConflict(
                existing.instrument_id().clone(),
            ));
        }

        self.listings.insert(key, listing);
        Ok(())
    }

    /// Finds a listing by its exact exchange, symbol, and normalized product.
    pub fn find_listing(
        &self,
        exchange: Exchange,
        symbol: &Symbol,
        product: &MarketProduct,
    ) -> Option<&InstrumentListing> {
        self.listings
            .get(&ListingKey::new(exchange, symbol, product))
    }

    /// Iterates over all registered listings in deterministic key order.
    pub fn listings(&self) -> impl Iterator<Item = &InstrumentListing> {
        self.listings.values()
    }

    /// Iterates over all listings associated with one canonical instrument.
    pub fn listings_for(
        &self,
        instrument_id: &InstrumentId,
    ) -> impl Iterator<Item = &InstrumentListing> {
        self.listings
            .values()
            .filter(move |listing| listing.instrument_id() == instrument_id)
    }

    /// Returns the number of registered canonical identities.
    pub fn instrument_count(&self) -> usize {
        self.instruments.len()
    }

    /// Returns the number of registered exchange listings.
    pub fn listing_count(&self) -> usize {
        self.listings.len()
    }
}
