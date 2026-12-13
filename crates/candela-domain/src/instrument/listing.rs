//! A provider-specific listing of a canonical instrument.

use crate::market::{Exchange, MarketProduct};

use super::{InstrumentId, Symbol};

/// A canonical instrument's listing on one exchange and market product.
///
/// The same instrument may have multiple listings across exchanges or products.
/// Provider-native instrument IDs and raw API categories remain adapter data;
/// this type contains only normalized domain information.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct InstrumentListing {
    instrument_id: InstrumentId,
    exchange: Exchange,
    symbol: Symbol,
    product: MarketProduct,
}

impl InstrumentListing {
    /// Creates a listing for a canonical instrument on a specific exchange.
    pub fn new(
        instrument_id: InstrumentId,
        exchange: Exchange,
        symbol: Symbol,
        product: MarketProduct,
    ) -> Self {
        Self {
            instrument_id,
            exchange,
            symbol,
            product,
        }
    }

    /// Returns the canonical instrument referenced by this listing.
    pub fn instrument_id(&self) -> &InstrumentId {
        &self.instrument_id
    }

    /// Returns the exchange hosting this listing.
    pub const fn exchange(&self) -> Exchange {
        self.exchange
    }

    /// Returns the exact provider-facing market symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }

    /// Returns the normalized market product and derivative terms.
    pub const fn product(&self) -> &MarketProduct {
        &self.product
    }
}
