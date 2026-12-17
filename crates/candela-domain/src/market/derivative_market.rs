//! Canonical derivative lifecycle, option terms, margin, and settlement models.

use crate::market_data::MarketTimestamp;

use super::{AssetCode, OptionContractTerms};

/// Classification of a derivative contract's lifecycle and economic structure.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ContractKind {
    /// Contract without a scheduled expiry.
    Perpetual,
    /// Contract with an exact UTC expiry or delivery instant.
    DatedFuture {
        /// Absolute instant at which the contract expires or is delivered.
        expiry: MarketTimestamp,
    },
    /// Option contract with complete exercise and settlement terms.
    Option {
        /// Complete option-specific economic terms.
        terms: OptionContractTerms,
    },
}

impl ContractKind {
    /// Returns the expiry instant for dated futures and options, or None for perpetuals.
    pub const fn expiry(&self) -> Option<MarketTimestamp> {
        match self {
            Self::Perpetual => None,
            Self::DatedFuture { expiry } => Some(*expiry),
            Self::Option { terms } => Some(terms.expiry()),
        }
    }

    /// Returns the option-specific terms, or None for futures and perpetuals.
    pub const fn option_terms(&self) -> Option<&OptionContractTerms> {
        match self {
            Self::Option { terms } => Some(terms),
            Self::Perpetual | Self::DatedFuture { .. } => None,
        }
    }
}

/// Payoff denomination model for a derivative contract, independent of account margin mode.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarginModel {
    /// Quote-denominated PnL, used by linear contracts and quote-settled options.
    Linear,
    /// Underlying-denominated PnL, used by inverse contracts.
    Inverse,
}

/// Explicit derivative contract terms independent of provider API naming.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct DerivativeMarket {
    contract_kind: ContractKind,
    margin_model: MarginModel,
    margin_asset: AssetCode,
    settlement_asset: AssetCode,
}

impl DerivativeMarket {
    /// Creates derivative terms with explicit lifecycle, margin, and settlement assets.
    pub const fn new(
        contract_kind: ContractKind,
        margin_model: MarginModel,
        margin_asset: AssetCode,
        settlement_asset: AssetCode,
    ) -> Self {
        Self {
            contract_kind,
            margin_model,
            margin_asset,
            settlement_asset,
        }
    }

    /// Returns the contract lifecycle and economic classification.
    pub const fn contract_kind(&self) -> &ContractKind {
        &self.contract_kind
    }

    /// Returns the contract's payoff denomination model.
    pub const fn margin_model(&self) -> MarginModel {
        self.margin_model
    }

    /// Returns the provider-defined reference margin asset of the contract.
    pub const fn margin_asset(&self) -> &AssetCode {
        &self.margin_asset
    }

    /// Returns the asset in which realized and unrealized PnL is settled.
    pub const fn settlement_asset(&self) -> &AssetCode {
        &self.settlement_asset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::{
        DerivativeOptionType, OptionExerciseStyle, OptionSettlementStyle, StrikePrice,
        StrikePriceError,
    };
    use crate::market_data::Price;
    use std::str::FromStr;

    #[test]
    fn represents_linear_usd_margined_perpetual_contracts_explicitly() {
        let market = DerivativeMarket::new(
            ContractKind::Perpetual,
            MarginModel::Linear,
            AssetCode::new("USDT").unwrap(),
            AssetCode::new("USDT").unwrap(),
        );

        assert_eq!(market.contract_kind(), &ContractKind::Perpetual);
        assert_eq!(market.contract_kind().expiry(), None);
        assert_eq!(market.margin_model(), MarginModel::Linear);
        assert_eq!(market.margin_asset().as_str(), "USDT");
        assert_eq!(market.settlement_asset().as_str(), "USDT");
    }

    #[test]
    fn represents_inverse_dated_futures_with_an_exact_expiry_instant() {
        let expiry = "2026-12-25T08:00:00Z".parse::<MarketTimestamp>().unwrap();
        let market = DerivativeMarket::new(
            ContractKind::DatedFuture { expiry },
            MarginModel::Inverse,
            AssetCode::new("BTC").unwrap(),
            AssetCode::new("BTC").unwrap(),
        );

        assert_eq!(
            market.contract_kind(),
            &ContractKind::DatedFuture { expiry }
        );
        assert_eq!(market.contract_kind().expiry(), Some(expiry));
        assert_eq!(market.margin_model(), MarginModel::Inverse);
        assert_eq!(market.margin_asset().as_str(), "BTC");
        assert_eq!(market.settlement_asset().as_str(), "BTC");
    }

    #[test]
    fn represents_cash_settled_european_options_with_exact_strike_and_expiry() {
        let expiry = "2027-03-27T08:00:00Z".parse::<MarketTimestamp>().unwrap();
        let strike = StrikePrice::new(Price::from_str("70000").unwrap()).unwrap();
        let terms = OptionContractTerms::new(
            expiry,
            strike,
            DerivativeOptionType::Put,
            OptionExerciseStyle::European,
            OptionSettlementStyle::CashSettled,
        );
        let market = DerivativeMarket::new(
            ContractKind::Option { terms },
            MarginModel::Linear,
            AssetCode::new("USDT").unwrap(),
            AssetCode::new("USDT").unwrap(),
        );

        assert_eq!(market.contract_kind().expiry(), Some(expiry));
        assert_eq!(market.contract_kind().option_terms(), Some(&terms));
        assert_eq!(terms.strike().value(), Price::from_str("70000").unwrap());
        assert_eq!(terms.option_type(), DerivativeOptionType::Put);
        assert_eq!(terms.exercise_style(), OptionExerciseStyle::European);
        assert_eq!(terms.settlement_style(), OptionSettlementStyle::CashSettled);
        assert_eq!(market.margin_model(), MarginModel::Linear);
        assert_eq!(market.settlement_asset().as_str(), "USDT");
    }

    #[test]
    fn strike_prices_must_be_strictly_positive() {
        assert_eq!(
            StrikePrice::new(Price::from_str("0").unwrap()),
            Err(StrikePriceError::NonPositive)
        );
        assert_eq!(
            StrikePrice::new(Price::from_str("-1").unwrap()),
            Err(StrikePriceError::NonPositive)
        );
        assert_eq!(
            StrikePrice::new(Price::from_str("0.01").unwrap())
                .unwrap()
                .value(),
            Price::from_str("0.01").unwrap()
        );
    }
}
