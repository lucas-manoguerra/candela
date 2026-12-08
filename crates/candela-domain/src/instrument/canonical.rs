//! Canonical economic identity of a tradable instrument.

use super::{AssetId, InstrumentId};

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
/// For spot instruments, `base_asset` and `quote_asset` define the traded pair.
/// For derivatives, they identify the underlying and quote denomination; exact
/// contract, margin, settlement, and expiry terms remain on each listing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalInstrument {
    id: InstrumentId,
    kind: InstrumentKind,
    base_asset: AssetId,
    quote_asset: AssetId,
}

impl CanonicalInstrument {
    /// Creates a canonical instrument with explicit economic asset identities.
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    #[test]
    fn canonical_derivative_identifies_underlying_and_quote_assets() {
        let instrument = CanonicalInstrument::new(
            InstrumentId::new("instrument:btc-usdt-perpetual").unwrap(),
            InstrumentKind::Derivative,
            AssetId::new("asset:bitcoin").unwrap(),
            AssetId::new("asset:tether").unwrap(),
        );

        assert_eq!(instrument.kind(), InstrumentKind::Derivative);
    }
}
