//! Canonical option-specific economic terms.

use crate::market_data::{MarketTimestamp, Price};
use thiserror::Error;

/// Call or put direction for an option contract.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum DerivativeOptionType {
    /// Right to buy the underlying at the strike.
    Call,
    /// Right to sell the underlying at the strike.
    Put,
}

/// Exercise convention for an option contract.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OptionExerciseStyle {
    /// Exercise is permitted only at expiry.
    European,
    /// Exercise is permitted at any time up to expiry.
    American,
    /// Exercise is permitted on specified dates up to expiry.
    Bermudan,
}

/// Settlement convention for an option contract.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OptionSettlementStyle {
    /// The payoff is settled in cash; the underlying is not delivered.
    CashSettled,
    /// Exercise results in delivery of the underlying asset.
    PhysicalDelivery,
}

/// Strictly positive strike price for a canonical option contract.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct StrikePrice(Price);

impl StrikePrice {
    /// Creates a strictly positive strike price.
    pub fn new(value: Price) -> Result<Self, StrikePriceError> {
        if !value.is_positive() {
            return Err(StrikePriceError::NonPositive);
        }
        Ok(Self(value))
    }

    /// Returns the exact strike price.
    pub const fn value(self) -> Price {
        self.0
    }
}

/// Error returned when an option strike price is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum StrikePriceError {
    /// An option strike must be strictly positive.
    #[error("option strike price must be greater than zero")]
    NonPositive,
}

/// Complete, provider-independent economic terms for an option contract.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OptionContractTerms {
    expiry: MarketTimestamp,
    strike: StrikePrice,
    option_type: DerivativeOptionType,
    exercise_style: OptionExerciseStyle,
    settlement_style: OptionSettlementStyle,
}

impl OptionContractTerms {
    /// Creates option terms with an exact expiry, strike, direction and settlement conventions.
    pub const fn new(
        expiry: MarketTimestamp,
        strike: StrikePrice,
        option_type: DerivativeOptionType,
        exercise_style: OptionExerciseStyle,
        settlement_style: OptionSettlementStyle,
    ) -> Self {
        Self {
            expiry,
            strike,
            option_type,
            exercise_style,
            settlement_style,
        }
    }

    /// Returns the exact UTC expiry instant.
    pub const fn expiry(self) -> MarketTimestamp {
        self.expiry
    }

    /// Returns the strictly positive strike.
    pub const fn strike(self) -> StrikePrice {
        self.strike
    }

    /// Returns whether the option is a Call or Put.
    pub const fn option_type(self) -> DerivativeOptionType {
        self.option_type
    }

    /// Returns the exercise convention.
    pub const fn exercise_style(self) -> OptionExerciseStyle {
        self.exercise_style
    }

    /// Returns the settlement convention.
    pub const fn settlement_style(self) -> OptionSettlementStyle {
        self.settlement_style
    }
}
