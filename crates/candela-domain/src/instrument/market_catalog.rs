//! In-memory, consistency-checked registry for assets, instruments, and listings.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::market::MarketProduct;

use super::{
    Asset, AssetId, CanonicalInstrument, InstrumentId, InstrumentKind, InstrumentListing,
    ListingCatalog, ListingCatalogError,
};

/// Errors returned when canonical market metadata is registered.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum MarketCatalogError {
    /// The same stable asset ID was registered with different metadata.
    #[error("asset `{0}` is already registered with different metadata")]
    AssetConflict(AssetId),
    /// An instrument references an asset that is not registered.
    #[error("instrument `{instrument_id}` references unknown asset `{asset_id}`")]
    UnknownAsset {
        /// Canonical instrument that references the missing asset.
        instrument_id: InstrumentId,
        /// Asset identity that has not been registered.
        asset_id: AssetId,
    },
    /// The same stable instrument ID was registered with different metadata.
    #[error("instrument `{0}` is already registered with different metadata")]
    InstrumentConflict(InstrumentId),
    /// Listing product classification differs from its canonical instrument.
    #[error("listing product does not match canonical instrument `{0}`")]
    ProductKindMismatch(InstrumentId),
    /// The underlying listing catalog rejected the listing.
    #[error(transparent)]
    Listing(#[from] ListingCatalogError),
}

/// In-memory canonical market catalog with referential and product-kind integrity.
///
/// Asset codes are deliberately not unique: stable IDs, not tickers, identify
/// assets. Instrument registration requires both referenced assets to exist.
/// Listings must agree with the canonical instrument's Spot/Derivative kind.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarketCatalog {
    assets: BTreeMap<AssetId, Asset>,
    instruments: BTreeMap<InstrumentId, CanonicalInstrument>,
    listings: ListingCatalog,
}

impl MarketCatalog {
    /// Creates an empty canonical market catalog.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers asset metadata. Exact replay is idempotent; conflicting reuse is rejected.
    pub fn register_asset(&mut self, asset: Asset) -> Result<bool, MarketCatalogError> {
        let id = asset.id().clone();
        if let Some(existing) = self.assets.get(&id) {
            return if existing == &asset {
                Ok(false)
            } else {
                Err(MarketCatalogError::AssetConflict(id))
            };
        }
        self.assets.insert(id, asset);
        Ok(true)
    }

    /// Returns an asset by its stable identity.
    pub fn asset(&self, id: &AssetId) -> Option<&Asset> {
        self.assets.get(id)
    }

    /// Registers a canonical instrument after validating its asset references.
    /// Exact replay is idempotent; an ID cannot be rebound to different metadata.
    pub fn register_instrument(
        &mut self,
        instrument: CanonicalInstrument,
    ) -> Result<bool, MarketCatalogError> {
        let id = instrument.id().clone();
        for asset_id in [instrument.base_asset(), instrument.quote_asset()] {
            if !self.assets.contains_key(asset_id) {
                return Err(MarketCatalogError::UnknownAsset {
                    instrument_id: id,
                    asset_id: asset_id.clone(),
                });
            }
        }

        if let Some(existing) = self.instruments.get(&id) {
            return if existing == &instrument {
                Ok(false)
            } else {
                Err(MarketCatalogError::InstrumentConflict(id))
            };
        }

        self.listings.register_instrument(id.clone());
        self.instruments.insert(id, instrument);
        Ok(true)
    }

    /// Returns a canonical instrument by its stable identity.
    pub fn instrument(&self, id: &InstrumentId) -> Option<&CanonicalInstrument> {
        self.instruments.get(id)
    }

    /// Registers an exchange listing after checking canonical product classification.
    pub fn add_listing(&mut self, listing: InstrumentListing) -> Result<(), MarketCatalogError> {
        let id = listing.instrument_id().clone();
        let instrument = self
            .instruments
            .get(&id)
            .ok_or_else(|| ListingCatalogError::UnknownInstrument(id.clone()))?;
        let matches = matches!(
            (&instrument.kind(), listing.product()),
            (InstrumentKind::Spot, MarketProduct::Spot)
                | (InstrumentKind::Derivative, MarketProduct::Derivative(_))
        );
        if !matches {
            return Err(MarketCatalogError::ProductKindMismatch(id));
        }
        self.listings.add_listing(listing)?;
        Ok(())
    }

    /// Finds a listing by its exact exchange, symbol, and normalized product.
    pub fn find_listing(
        &self,
        exchange: crate::market::Exchange,
        symbol: &super::Symbol,
        product: &MarketProduct,
    ) -> Option<&InstrumentListing> {
        self.listings.find_listing(exchange, symbol, product)
    }

    /// Iterates over listings associated with a canonical instrument.
    pub fn listings_for(&self, id: &InstrumentId) -> impl Iterator<Item = &InstrumentListing> {
        self.listings.listings_for(id)
    }

    /// Returns the number of registered assets.
    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    /// Returns the number of registered canonical instruments.
    pub fn instrument_count(&self) -> usize {
        self.instruments.len()
    }

    /// Returns the number of registered exchange listings.
    pub fn listing_count(&self) -> usize {
        self.listings.listing_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::{AssetCode, Exchange};

    fn asset(id: &str, code: &str, name: &str) -> Asset {
        Asset::new(
            AssetId::new(id).unwrap(),
            AssetCode::new(code).unwrap(),
            name,
        )
        .unwrap()
    }

    fn instrument(kind: InstrumentKind) -> CanonicalInstrument {
        CanonicalInstrument::new(
            InstrumentId::new("instrument:btc-usdt").unwrap(),
            kind,
            AssetId::new("asset:btc").unwrap(),
            AssetId::new("asset:usdt").unwrap(),
        )
    }

    #[test]
    fn asset_registration_is_idempotent_and_allows_duplicate_tickers() {
        let mut catalog = MarketCatalog::new();
        let btc = asset("asset:btc", "BTC", "Bitcoin");
        assert_eq!(catalog.register_asset(btc.clone()), Ok(true));
        assert_eq!(catalog.register_asset(btc), Ok(false));
        assert_eq!(
            catalog.register_asset(asset("asset:wrapped-btc", "BTC", "Wrapped Bitcoin")),
            Ok(true)
        );
        assert_eq!(catalog.asset_count(), 2);
    }

    #[test]
    fn conflicting_asset_metadata_is_rejected_without_mutation() {
        let mut catalog = MarketCatalog::new();
        catalog
            .register_asset(asset("asset:btc", "BTC", "Bitcoin"))
            .unwrap();
        assert_eq!(
            catalog.register_asset(asset("asset:btc", "XBT", "Bitcoin")),
            Err(MarketCatalogError::AssetConflict(
                AssetId::new("asset:btc").unwrap()
            ))
        );
        assert_eq!(catalog.asset_count(), 1);
    }

    #[test]
    fn instrument_requires_registered_assets_and_exact_replay_is_idempotent() {
        let mut catalog = MarketCatalog::new();
        assert!(matches!(
            catalog.register_instrument(instrument(InstrumentKind::Spot)),
            Err(MarketCatalogError::UnknownAsset { .. })
        ));
        catalog
            .register_asset(asset("asset:btc", "BTC", "Bitcoin"))
            .unwrap();
        catalog
            .register_asset(asset("asset:usdt", "USDT", "Tether"))
            .unwrap();
        assert_eq!(
            catalog.register_instrument(instrument(InstrumentKind::Spot)),
            Ok(true)
        );
        assert_eq!(
            catalog.register_instrument(instrument(InstrumentKind::Spot)),
            Ok(false)
        );
        assert_eq!(catalog.instrument_count(), 1);
    }

    #[test]
    fn listing_product_must_match_canonical_instrument_kind() {
        let mut catalog = MarketCatalog::new();
        catalog
            .register_asset(asset("asset:btc", "BTC", "Bitcoin"))
            .unwrap();
        catalog
            .register_asset(asset("asset:usdt", "USDT", "Tether"))
            .unwrap();
        catalog
            .register_instrument(instrument(InstrumentKind::Spot))
            .unwrap();
        let listing = InstrumentListing::new(
            InstrumentId::new("instrument:btc-usdt").unwrap(),
            Exchange::Binance,
            super::super::Symbol::new("BTCUSDT").unwrap(),
            MarketProduct::Derivative(crate::market::DerivativeMarket::new(
                crate::market::ContractKind::Perpetual,
                crate::market::MarginModel::Linear,
                AssetCode::new("USDT").unwrap(),
                AssetCode::new("USDT").unwrap(),
            )),
        );
        assert!(matches!(
            catalog.add_listing(listing),
            Err(MarketCatalogError::ProductKindMismatch(_))
        ));
        assert_eq!(catalog.listing_count(), 0);
    }
}
