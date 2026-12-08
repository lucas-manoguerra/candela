use super::{InstrumentId, Symbol, VenueId};

/// Instrument identity and its current market-facing listing information.
///
/// An instrument identifier remains stable when a symbol or venue changes.
/// Venue is optional because some instruments are not tied to one listing venue
/// (for example, provider-aggregated or decentralized markets).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Instrument {
    id: InstrumentId,
    symbol: Symbol,
    venue: Option<VenueId>,
}

impl Instrument {
    /// Creates an instrument with an optional venue association.
    pub fn new(id: InstrumentId, symbol: Symbol, venue: Option<VenueId>) -> Self {
        Self { id, symbol, venue }
    }

    /// Returns the stable instrument identity.
    pub fn id(&self) -> &InstrumentId {
        &self.id
    }

    /// Returns the current market-facing symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }

    /// Returns the associated venue, if the instrument has one.
    pub fn venue(&self) -> Option<&VenueId> {
        self.venue.as_ref()
    }
}
