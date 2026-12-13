//! Typed declaration of the exchange market universe queried by discovery.

use candela_domain::market::Exchange;

/// A normalized market family selected by a discovery query.
///
/// `Derivatives` represents a query intentionally spanning multiple derivative
/// families. It must not be used for a narrower query such as Linear only.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarketDiscoveryMarketFamily {
    /// Spot instruments.
    Spot,
    /// Linear-margined derivative instruments.
    LinearDerivatives,
    /// Inverse-margined derivative instruments.
    InverseDerivatives,
    /// Option contracts, independent of their margin model.
    Options,
    /// A deliberately mixed query covering multiple derivative families.
    Derivatives,
}

/// Declares whether a discovery query targets the full market or a filtered subset.
///
/// This is caller-declared query intent, not evidence that a provider actually
/// returned every instrument or lifecycle state. Traversal and consistency must
/// be established independently before absence-based reconciliation is possible.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarketDiscoveryCoverage {
    /// The query is intended to cover the complete selected market family.
    ///
    /// This declaration alone never authorizes absence-based reconciliation.
    FullMarket,
    /// The query intentionally restricts the selected market family.
    Filtered,
}

/// Exact exchange and normalized market-family scope of a discovery query.
///
/// The scope describes *what was requested*, not whether the request completed,
/// whether every lifecycle-state partition was included, or whether multiple
/// responses represent one consistent point in time.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MarketDiscoveryScope {
    exchange: Exchange,
    market_family: MarketDiscoveryMarketFamily,
    coverage: MarketDiscoveryCoverage,
}

impl MarketDiscoveryScope {
    /// Declares a discovery query's exchange, market family, and intended coverage.
    pub const fn new(
        exchange: Exchange,
        market_family: MarketDiscoveryMarketFamily,
        coverage: MarketDiscoveryCoverage,
    ) -> Self {
        Self {
            exchange,
            market_family,
            coverage,
        }
    }

    /// Returns the exchange targeted by the query.
    pub const fn exchange(self) -> Exchange {
        self.exchange
    }

    /// Returns the normalized market family targeted by the query.
    pub const fn market_family(self) -> MarketDiscoveryMarketFamily {
        self.market_family
    }

    /// Returns the caller-declared query coverage.
    pub const fn coverage(self) -> MarketDiscoveryCoverage {
        self.coverage
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_exact_exchange_market_family_and_coverage() {
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::InverseDerivatives,
            MarketDiscoveryCoverage::FullMarket,
        );

        assert_eq!(scope.exchange(), Exchange::Bybit);
        assert_eq!(
            scope.market_family(),
            MarketDiscoveryMarketFamily::InverseDerivatives
        );
        assert_eq!(scope.coverage(), MarketDiscoveryCoverage::FullMarket);
    }

    #[test]
    fn distinguishes_filtered_and_full_market_query_intent() {
        let full = MarketDiscoveryScope::new(
            Exchange::Binance,
            MarketDiscoveryMarketFamily::Spot,
            MarketDiscoveryCoverage::FullMarket,
        );
        let filtered = MarketDiscoveryScope::new(
            Exchange::Binance,
            MarketDiscoveryMarketFamily::Spot,
            MarketDiscoveryCoverage::Filtered,
        );

        assert_ne!(full, filtered);
    }

    #[test]
    fn supports_a_deliberately_mixed_derivative_family() {
        let scope = MarketDiscoveryScope::new(
            Exchange::Okx,
            MarketDiscoveryMarketFamily::Derivatives,
            MarketDiscoveryCoverage::Filtered,
        );

        assert_eq!(
            scope.market_family(),
            MarketDiscoveryMarketFamily::Derivatives
        );
    }
}
