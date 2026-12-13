//! Explicit denomination for exchange order quantities and derivative contract sizes.

use crate::{market::AssetCode, market_data::Volume};

use thiserror::Error;

/// Exact underlying or quote-asset amount represented by one derivative contract.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ContractSize {
    amount: Volume,
    asset: AssetCode,
}

impl ContractSize {
    /// Creates a positive contract multiplier with an explicit asset denomination.
    pub fn new(amount: Volume, asset: AssetCode) -> Result<Self, ContractSizeError> {
        if amount.is_zero() {
            return Err(ContractSizeError::NonPositive);
        }
        Ok(Self { amount, asset })
    }

    /// Returns the exact amount represented by one contract.
    pub const fn amount(&self) -> Volume {
        self.amount
    }

    /// Returns the asset in which the contract size is denominated.
    pub const fn asset(&self) -> &AssetCode {
        &self.asset
    }
}

/// Error returned when a derivative contract size is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum ContractSizeError {
    /// A contract size must be strictly positive.
    #[error("contract size must be greater than zero")]
    NonPositive,
}

/// Unit in which an exchange expresses order quantity increments and minimums.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OrderQuantityUnit {
    /// Quantity is denominated in the canonical instrument's base asset.
    BaseAsset,
    /// Quantity is a number of contracts, each representing an explicit asset amount.
    Contracts(ContractSize),
}
