use super::{MarketCatalog, MarketCatalogError};
use crate::instrument::{InstrumentListing, InstrumentTradingRules, TradingRulesCatalogError};

impl MarketCatalog {
    /// Appends an immutable rules snapshot for an already registered listing.
    /// Exact replay is idempotent; revisions and observation times must advance.
    pub fn append_trading_rules(
        &mut self,
        snapshot: InstrumentTradingRules,
    ) -> Result<bool, MarketCatalogError> {
        let listing = snapshot.listing();
        let registered = self
            .listings
            .find_listing(listing.exchange(), listing.symbol(), listing.product())
            .is_some_and(|existing| existing == listing);
        if !registered {
            return Err(TradingRulesCatalogError::UnknownListing.into());
        }
        self.trading_rules.append(snapshot).map_err(Into::into)
    }

    /// Returns the latest rules snapshot for an exact registered listing.
    pub fn current_trading_rules(
        &self,
        listing: &InstrumentListing,
    ) -> Option<&InstrumentTradingRules> {
        self.trading_rules.current(listing)
    }

    /// Iterates over the immutable rules history for an exact listing, oldest first.
    pub fn trading_rules_history(
        &self,
        listing: &InstrumentListing,
    ) -> impl Iterator<Item = &InstrumentTradingRules> {
        self.trading_rules.history(listing)
    }
}
