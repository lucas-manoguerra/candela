//! In-memory, consistency-checked registry for assets, instruments, listings, and rules.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::market::MarketProduct;

use super::trading_rules_catalog::TradingRulesCatalog;

use super::{
    Asset, AssetId, CanonicalDerivativeTerms, CanonicalInstrument, ExchangeAssetReference,
    InstrumentId, InstrumentKind, InstrumentListing, InstrumentTradingRules, ListingCatalog,
    ListingCatalogError, TradingRulesCatalogError,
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
    /// An exchange asset reference targets an asset that is not registered.
    #[error("exchange asset reference `{reference}` targets unknown asset `{asset_id}`")]
    UnknownAssetReferenceTarget {
        /// Exchange-scoped reference being bound.
        reference: ExchangeAssetReference,
        /// Canonical asset identity that has not been registered.
        asset_id: AssetId,
    },
    /// An exchange asset reference is already bound to another canonical asset.
    #[error("exchange asset reference `{reference}` is already bound to asset `{existing}`")]
    AssetReferenceConflict {
        /// Exchange-scoped reference whose binding conflicts.
        reference: ExchangeAssetReference,
        /// Existing canonical asset identity.
        existing: AssetId,
    },
    /// The same stable instrument ID was registered with different metadata.
    #[error("instrument `{0}` is already registered with different metadata")]
    InstrumentConflict(InstrumentId),
    /// A spot asset pair is already assigned to another canonical instrument ID.
    #[error(
        "spot asset pair `{base_asset}/{quote_asset}` is already assigned to instrument `{existing}`"
    )]
    SpotInstrumentIdentityConflict {
        /// Base asset identity in the conflicting pair.
        base_asset: AssetId,
        /// Quote asset identity in the conflicting pair.
        quote_asset: AssetId,
        /// Existing canonical instrument identity.
        existing: InstrumentId,
    },
    /// A derivative contract identity is already assigned to another canonical instrument ID.
    #[error("derivative contract identity is already assigned to instrument `{existing}`")]
    DerivativeInstrumentIdentityConflict {
        /// Existing canonical instrument identity.
        existing: InstrumentId,
    },
    /// Listing product classification differs from its canonical instrument.
    #[error("listing product does not match canonical instrument `{0}`")]
    ProductKindMismatch(InstrumentId),
    /// The underlying listing catalog rejected the listing.
    #[error(transparent)]
    Listing(#[from] ListingCatalogError),
    /// The trading-rules history rejected a snapshot.
    #[error(transparent)]
    TradingRules(#[from] TradingRulesCatalogError),
}

/// In-memory canonical market catalog with referential and product-kind integrity.
///
/// Asset codes are deliberately not unique: stable IDs, not tickers, identify
/// assets. Instrument registration requires both referenced assets to exist.
/// Listings must agree with the canonical instrument's Spot/Derivative kind.
/// Trading rules are immutable, listing-scoped snapshots retained by revision.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarketCatalog {
    assets: BTreeMap<AssetId, Asset>,
    instruments: BTreeMap<InstrumentId, CanonicalInstrument>,
    spot_instruments: BTreeMap<SpotInstrumentKey, InstrumentId>,
    derivative_instruments: BTreeMap<DerivativeInstrumentKey, InstrumentId>,
    asset_references: BTreeMap<ExchangeAssetReference, AssetId>,
    listings: ListingCatalog,
    trading_rules: TradingRulesCatalog,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct SpotInstrumentKey {
    base_asset: AssetId,
    quote_asset: AssetId,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct DerivativeInstrumentKey {
    base_asset: AssetId,
    quote_asset: AssetId,
    terms: CanonicalDerivativeTerms,
}

impl DerivativeInstrumentKey {
    fn new(base_asset: &AssetId, quote_asset: &AssetId, terms: &CanonicalDerivativeTerms) -> Self {
        Self {
            base_asset: base_asset.clone(),
            quote_asset: quote_asset.clone(),
            terms: terms.clone(),
        }
    }
}

impl SpotInstrumentKey {
    fn new(base_asset: &AssetId, quote_asset: &AssetId) -> Self {
        Self {
            base_asset: base_asset.clone(),
            quote_asset: quote_asset.clone(),
        }
    }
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

    /// Binds an exact exchange-scoped reference to a registered canonical asset.
    ///
    /// Exact replay is idempotent. A reference cannot be silently reassigned,
    /// and the target asset must already exist. No ticker or fuzzy matching occurs.
    pub fn bind_asset_reference(
        &mut self,
        reference: ExchangeAssetReference,
        asset_id: AssetId,
    ) -> Result<bool, MarketCatalogError> {
        if !self.assets.contains_key(&asset_id) {
            return Err(MarketCatalogError::UnknownAssetReferenceTarget {
                reference,
                asset_id,
            });
        }
        if let Some(existing) = self.asset_references.get(&reference) {
            return if existing == &asset_id {
                Ok(false)
            } else {
                Err(MarketCatalogError::AssetReferenceConflict {
                    reference,
                    existing: existing.clone(),
                })
            };
        }
        self.asset_references.insert(reference, asset_id);
        Ok(true)
    }

    /// Resolves an exact exchange-scoped reference to its canonical asset ID.
    pub fn asset_id_for_reference(&self, reference: &ExchangeAssetReference) -> Option<&AssetId> {
        self.asset_references.get(reference)
    }

    /// Returns the number of explicit exchange asset-reference bindings.
    pub fn asset_reference_count(&self) -> usize {
        self.asset_references.len()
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

        if let Some(terms) = instrument.derivative_terms() {
            for asset_id in [
                terms.margin_asset(),
                terms.settlement_asset(),
                terms.contract_size().asset(),
            ] {
                if !self.assets.contains_key(asset_id) {
                    return Err(MarketCatalogError::UnknownAsset {
                        instrument_id: id,
                        asset_id: asset_id.clone(),
                    });
                }
            }
        }

        if let Some(existing) = self.instruments.get(&id) {
            return if existing == &instrument {
                Ok(false)
            } else {
                Err(MarketCatalogError::InstrumentConflict(id))
            };
        }

        let spot_key = (instrument.kind() == InstrumentKind::Spot)
            .then(|| SpotInstrumentKey::new(instrument.base_asset(), instrument.quote_asset()));
        if let Some(key) = &spot_key
            && let Some(existing) = self.spot_instruments.get(key)
        {
            return Err(MarketCatalogError::SpotInstrumentIdentityConflict {
                base_asset: key.base_asset.clone(),
                quote_asset: key.quote_asset.clone(),
                existing: existing.clone(),
            });
        }

        let derivative_key = instrument.derivative_terms().map(|terms| {
            DerivativeInstrumentKey::new(instrument.base_asset(), instrument.quote_asset(), terms)
        });
        if let Some(key) = &derivative_key
            && let Some(existing) = self.derivative_instruments.get(key)
        {
            return Err(MarketCatalogError::DerivativeInstrumentIdentityConflict {
                existing: existing.clone(),
            });
        }

        self.listings.register_instrument(id.clone());
        if let Some(key) = spot_key {
            self.spot_instruments.insert(key, id.clone());
        }
        if let Some(key) = derivative_key {
            self.derivative_instruments.insert(key, id.clone());
        }
        self.instruments.insert(id, instrument);
        Ok(true)
    }

    /// Returns a canonical instrument by its stable identity.
    pub fn instrument(&self, id: &InstrumentId) -> Option<&CanonicalInstrument> {
        self.instruments.get(id)
    }

    /// Resolves an exact spot base/quote asset pair to its registered instrument ID.
    ///
    /// Asset identities, not tickers or exchange symbols, define the pair. The
    /// catalog never creates an ID; callers must explicitly register the canonical
    /// instrument first. Derivative identity is intentionally not inferred here.
    pub fn spot_instrument_id(
        &self,
        base_asset: &AssetId,
        quote_asset: &AssetId,
    ) -> Option<&InstrumentId> {
        self.spot_instruments
            .get(&SpotInstrumentKey::new(base_asset, quote_asset))
    }

    /// Resolves an exact canonical derivative contract specification to its instrument ID.
    ///
    /// All asset references are stable IDs. Incomplete legacy derivative metadata is
    /// intentionally not indexed, and no exchange symbol or ticker matching occurs.
    pub fn derivative_instrument_id(
        &self,
        base_asset: &AssetId,
        quote_asset: &AssetId,
        terms: &CanonicalDerivativeTerms,
    ) -> Option<&InstrumentId> {
        self.derivative_instruments
            .get(&DerivativeInstrumentKey::new(
                base_asset,
                quote_asset,
                terms,
            ))
    }

    /// Registers an exchange listing after checking canonical product classification.
    ///
    /// For derivatives, this checks the product class only. The caller must resolve
    /// exchange-specific asset references and verify the complete contract terms
    /// before associating a listing with a canonical instrument; ticker strings are
    /// never treated as proof of economic equivalence.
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

    /// Appends an immutable rules snapshot for an already registered listing.
    /// Exact replay is idempotent; revisions and observation times must advance.
    pub fn append_trading_rules(
        &mut self,
        snapshot: InstrumentTradingRules,
    ) -> Result<bool, MarketCatalogError> {
        let listing = snapshot.listing();
        let registered = self
            .listings
            .find_listing(listing.exchange(), listing.symbol(), listing.product())
            .is_some_and(|existing| existing == listing);
        if !registered {
            return Err(TradingRulesCatalogError::UnknownListing.into());
        }
        self.trading_rules.append(snapshot).map_err(Into::into)
    }

    /// Returns the latest rules snapshot for an exact registered listing.
    pub fn current_trading_rules(
        &self,
        listing: &InstrumentListing,
    ) -> Option<&InstrumentTradingRules> {
        self.trading_rules.current(listing)
    }

    /// Iterates over the immutable rules history for an exact listing, oldest first.
    pub fn trading_rules_history(
        &self,
        listing: &InstrumentListing,
    ) -> impl Iterator<Item = &InstrumentTradingRules> {
        self.trading_rules.history(listing)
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

    /// Returns the number of listings with retained rules history.
    pub fn trading_rules_listing_count(&self) -> usize {
        self.trading_rules.listing_count()
    }

    /// Returns the total number of retained rules snapshots.
    pub fn trading_rules_snapshot_count(&self) -> usize {
        self.trading_rules.snapshot_count()
    }
}
