//! Canonical economic identity of a tradable instrument.

use super::{AssetId, CanonicalDerivativeTerms, InstrumentId};

/// Broad economic classification of a canonical instrument.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum InstrumentKind {
    /// Exchange of a base asset for a quote asset with spot settlement.
    Spot,
    /// Derivative whose value references a base/underlying asset and quote asset.
    Derivative,
}

/// Canonical instrument definition independent of exchange symbols.
///
/// For Spot instruments, `base_asset` and `quote_asset` define the ordered traded
/// pair. Derivatives created with [`new_derivative`](Self::new_derivative) also
/// carry stable, asset-denominated contract terms. The general constructor is
/// retained for metadata that has not yet been enriched with derivative terms;
/// such an instrument cannot participate in canonical derivative resolution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalInstrument {
    id: InstrumentId,
    kind: InstrumentKind,
    base_asset: AssetId,
    quote_asset: AssetId,
    derivative_terms: Option<CanonicalDerivativeTerms>,
}

impl CanonicalInstrument {
    /// Creates a canonical instrument with explicit base/underlying and quote assets.
    ///
    /// Use [`new_derivative`](Self::new_derivative) when registering a derivative
    /// that must be resolved by its complete economic contract identity.
    pub fn new(
        id: InstrumentId,
        kind: InstrumentKind,
        base_asset: AssetId,
        quote_asset: AssetId,
    ) -> Self {
        Self {
            id,
            kind,
            base_asset,
            quote_asset,
            derivative_terms: None,
        }
    }

    /// Creates a derivative instrument with complete canonical contract terms.
    pub fn new_derivative(
        id: InstrumentId,
        base_asset: AssetId,
        quote_asset: AssetId,
        terms: CanonicalDerivativeTerms,
    ) -> Self {
        Self {
            id,
            kind: InstrumentKind::Derivative,
            base_asset,
            quote_asset,
            derivative_terms: Some(terms),
        }
    }

    /// Returns the stable instrument identity.
    pub const fn id(&self) -> &InstrumentId {
        &self.id
    }

    /// Returns the economic instrument classification.
    pub const fn kind(&self) -> InstrumentKind {
        self.kind
    }

    /// Returns the base or underlying asset identity.
    pub const fn base_asset(&self) -> &AssetId {
        &self.base_asset
    }

    /// Returns the quote asset identity.
    pub const fn quote_asset(&self) -> &AssetId {
        &self.quote_asset
    }

    /// Returns complete canonical derivative terms, when they have been registered.
    pub const fn derivative_terms(&self) -> Option<&CanonicalDerivativeTerms> {
        self.derivative_terms.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        instrument::CanonicalContractSize,
        market::{ContractKind, MarginModel},
        market_data::Volume,
    };

    #[test]
    fn canonical_spot_pair_uses_asset_ids_not_exchange_symbols() {
        let instrument = CanonicalInstrument::new(
            InstrumentId::new("instrument:btc-usdt-spot").unwrap(),
            InstrumentKind::Spot,
            AssetId::new("asset:bitcoin").unwrap(),
            AssetId::new("asset:tether").unwrap(),
        );

        assert_eq!(instrument.kind(), InstrumentKind::Spot);
        assert_eq!(instrument.base_asset().as_str(), "asset:bitcoin");
        assert_eq!(instrument.quote_asset().as_str(), "asset:tether");
        assert!(instrument.derivative_terms().is_none());
    }

    #[test]
    fn canonical_derivative_carries_stable_contract_asset_identities() {
        let size = CanonicalContractSize::new(
            "0.001".parse::<Volume>().unwrap(),
            AssetId::new("asset:bitcoin").unwrap(),
        )
        .unwrap();
        let terms = CanonicalDerivativeTerms::new(
            ContractKind::Perpetual,
            MarginModel::Linear,
            AssetId::new("asset:tether").unwrap(),
            AssetId::new("asset:tether").unwrap(),
            size,
        );
        let instrument = CanonicalInstrument::new_derivative(
            InstrumentId::new("instrument:btc-usdt-perpetual").unwrap(),
            AssetId::new("asset:bitcoin").unwrap(),
            AssetId::new("asset:tether").unwrap(),
            terms,
        );

        assert_eq!(instrument.kind(), InstrumentKind::Derivative);
        assert_eq!(
            instrument.derivative_terms().unwrap().margin_model(),
            MarginModel::Linear
        );
    }
}
