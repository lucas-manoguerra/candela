use super::DerivativeMarket;

/// Normalized product class listed by an exchange.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarketProduct {
    /// Cash market where the buyer receives the underlying asset.
    Spot,
    /// Leveraged derivative contract with explicit margin and settlement terms.
    Derivative(DerivativeMarket),
}
