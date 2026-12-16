//! Stable, asset-denominated terms used to identify canonical derivative contracts.

use thiserror::Error;

use crate::{
    market::{ContractKind, MarginModel},
    market_data::Volume,
};

use super::AssetId;

/// Exact amount and stable asset identity represented by one derivative contract.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CanonicalContractSize {
    amount: Volume,
    asset: AssetId,
}

impl CanonicalContractSize {
    /// Creates a positive contract multiplier denominated in a canonical asset.
    pub fn new(amount: Volume, asset: AssetId) -> Result<Self, CanonicalContractSizeError> {
        if amount.is_zero() {
            return Err(CanonicalContractSizeError::NonPositive);
        }
        Ok(Self { amount, asset })
    }

    /// Returns the exact amount represented by one contract.
    pub const fn amount(&self) -> Volume {
        self.amount
    }

    /// Returns the stable asset identity used to denominate one contract.
    pub const fn asset(&self) -> &AssetId {
        &self.asset
    }
}

/// Error returned when canonical contract size is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum CanonicalContractSizeError {
    /// A contract multiplier must be strictly positive.
    #[error("canonical contract size must be greater than zero")]
    NonPositive,
}

/// Economic terms that distinguish one canonical derivative contract, including options, from another.
///
/// Asset references use stable `AssetId` values rather than exchange tickers. The
/// contract size describes the exact amount and denomination represented by one
/// contract; listing-specific quantity increments and minimums remain trading rules.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CanonicalDerivativeTerms {
    contract_kind: ContractKind,
    margin_model: MarginModel,
    margin_asset: AssetId,
    settlement_asset: AssetId,
    contract_size: CanonicalContractSize,
}

impl CanonicalDerivativeTerms {
    /// Creates explicit economic terms for a canonical derivative instrument.
    pub const fn new(
        contract_kind: ContractKind,
        margin_model: MarginModel,
        margin_asset: AssetId,
        settlement_asset: AssetId,
        contract_size: CanonicalContractSize,
    ) -> Self {
        Self {
            contract_kind,
            margin_model,
            margin_asset,
            settlement_asset,
            contract_size,
        }
    }

    /// Returns the contract lifecycle, including exact expiry and option-specific terms.
    pub const fn contract_kind(&self) -> &ContractKind {
        &self.contract_kind
    }

    /// Returns the quote-denominated or underlying-denominated payoff model.
    pub const fn margin_model(&self) -> MarginModel {
        self.margin_model
    }

    /// Returns the stable identity of the contract reference margin asset.
    pub const fn margin_asset(&self) -> &AssetId {
        &self.margin_asset
    }

    /// Returns the stable settlement asset identity.
    pub const fn settlement_asset(&self) -> &AssetId {
        &self.settlement_asset
    }

    /// Returns the exact per-contract multiplier and its stable denomination.
    pub const fn contract_size(&self) -> &CanonicalContractSize {
        &self.contract_size
    }
}
