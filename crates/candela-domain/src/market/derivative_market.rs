use crate::market_data::MarketTimestamp;

/// Classification of a derivative contract's lifecycle.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ContractKind {
    /// Contract without a scheduled expiry.
    Perpetual,
    /// Contract with an exact UTC expiry or delivery instant.
    DatedFuture {
        /// Absolute instant at which the contract expires or is delivered.
        expiry: MarketTimestamp,
    },
}

impl ContractKind {
    /// Returns the expiry instant for dated futures, or `None` for perpetuals.
    pub const fn expiry(&self) -> Option<MarketTimestamp> {
        match self {
            Self::Perpetual => None,
            Self::DatedFuture { expiry } => Some(*expiry),
        }
    }
}

/// Collateral and payoff denomination model for a derivative contract.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarginModel {
    /// Linear contract whose PnL is denominated in the quote/margin asset.
    Linear,
    /// Inverse contract whose PnL is denominated in the underlying asset.
    Inverse,
}

use super::AssetCode;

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

    /// Returns the contract lifecycle classification.
    pub const fn contract_kind(&self) -> &ContractKind {
        &self.contract_kind
    }

    /// Returns the margin and payoff model.
    pub const fn margin_model(&self) -> MarginModel {
        self.margin_model
    }

    /// Returns the collateral asset.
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
    use crate::market::AssetCode;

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
}
