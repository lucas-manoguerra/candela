//! Immutable, versioned trading constraints for an exchange instrument listing.

use thiserror::Error;

use crate::market::AssetCode;

use crate::market_data::{MarketTimestamp, Notional, Price, Volume};

use super::{InstrumentListing, OrderQuantityUnit};

/// Errors returned when a trading-rules snapshot contains invalid constraints.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum TradingRulesError {
    /// A rules revision must be greater than zero.
    #[error("trading rules revision must be greater than zero")]
    ZeroRevision,
    /// A price increment must be strictly positive.
    #[error("price increment must be greater than zero")]
    NonPositivePriceIncrement,
    /// A quantity increment must be strictly positive.
    #[error("quantity increment must be greater than zero")]
    ZeroQuantityIncrement,
    /// Spot order quantities cannot be denominated in derivative contracts.
    #[error("spot order quantity must be denominated in the base asset")]
    ContractQuantityForSpot,
}

/// Monotonically increasing revision assigned to a listing's rules history.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RulesRevision(u64);

impl RulesRevision {
    /// Creates a non-zero revision number.
    pub fn new(value: u64) -> Result<Self, TradingRulesError> {
        if value == 0 {
            return Err(TradingRulesError::ZeroRevision);
        }
        Ok(Self(value))
    }

    /// Returns the revision number.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Strictly positive price movement allowed by the venue.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PriceIncrement(Price);

impl PriceIncrement {
    /// Creates a positive price increment.
    pub fn new(value: Price) -> Result<Self, TradingRulesError> {
        if !value.is_positive() {
            return Err(TradingRulesError::NonPositivePriceIncrement);
        }
        Ok(Self(value))
    }

    /// Returns the exact price increment.
    pub const fn value(self) -> Price {
        self.0
    }
}

/// Strictly positive quantity movement in the listing native quantity unit.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct QuantityIncrement(Volume);

impl QuantityIncrement {
    /// Creates a positive quantity increment.
    pub fn new(value: Volume) -> Result<Self, TradingRulesError> {
        if value.is_zero() {
            return Err(TradingRulesError::ZeroQuantityIncrement);
        }
        Ok(Self(value))
    }

    /// Returns the exact quantity increment.
    pub const fn value(self) -> Volume {
        self.0
    }
}

/// Minimum order quantity in the listing native quantity unit.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MinimumQuantity(Volume);

impl MinimumQuantity {
    /// Creates a minimum quantity from a non-negative exact volume. Zero is a valid threshold.
    pub const fn new(value: Volume) -> Self {
        Self(value)
    }

    /// Returns the exact minimum quantity.
    pub const fn value(self) -> Volume {
        self.0
    }
}

/// Minimum notional accepted by the venue, with its denomination made explicit.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MinimumNotional {
    value: Notional,
    asset: AssetCode,
}

impl MinimumNotional {
    /// Creates a minimum notional threshold with an explicit denomination.
    pub const fn new(value: Notional, asset: AssetCode) -> Self {
        Self { value, asset }
    }

    /// Returns the exact notional threshold.
    pub const fn value(&self) -> Notional {
        self.value
    }

    /// Returns the asset code that denominates the notional threshold.
    pub const fn asset(&self) -> &AssetCode {
        &self.asset
    }
}

/// Normalized lifecycle state of a listed instrument.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TradingStatus {
    /// Provider state is not yet recognized; trading must not be assumed enabled.
    Unknown,
    /// The instrument is announced but has not started trading.
    PreLaunch,
    /// The venue currently accepts trading activity.
    Trading,
    /// Trading is temporarily suspended or halted.
    Suspended,
    /// The venue has permanently removed the instrument.
    Delisted,
}

/// Immutable exchange rules observed for one exact instrument listing.
///
/// A changed rule set is represented by a new revision, never by mutating this
/// snapshot. `observed_at` records when Candela received the snapshot; it is
/// not an exchange-provided effective timestamp. The revision is assigned by
/// the catalog/ingestion boundary and is scoped to this listing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstrumentTradingRules {
    listing: InstrumentListing,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
    price_increment: PriceIncrement,
    quantity_increment: QuantityIncrement,
    quantity_unit: OrderQuantityUnit,
    minimum_quantity: Option<MinimumQuantity>,
    minimum_notional: Option<MinimumNotional>,
    status: TradingStatus,
}

impl InstrumentTradingRules {
    /// Creates an immutable rules snapshot for an exchange listing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        listing: InstrumentListing,
        revision: RulesRevision,
        observed_at: MarketTimestamp,
        price_increment: PriceIncrement,
        quantity_increment: QuantityIncrement,
        quantity_unit: OrderQuantityUnit,
        minimum_quantity: Option<MinimumQuantity>,
        minimum_notional: Option<MinimumNotional>,
        status: TradingStatus,
    ) -> Result<Self, TradingRulesError> {
        if matches!(listing.product(), crate::market::MarketProduct::Spot)
            && matches!(&quantity_unit, OrderQuantityUnit::Contracts(_))
        {
            return Err(TradingRulesError::ContractQuantityForSpot);
        }

        Ok(Self {
            listing,
            revision,
            observed_at,
            price_increment,
            quantity_increment,
            quantity_unit,
            minimum_quantity,
            minimum_notional,
            status,
        })
    }

    /// Returns the listing these rules apply to.
    pub const fn listing(&self) -> &InstrumentListing {
        &self.listing
    }

    /// Returns the listing-scoped revision.
    pub const fn revision(&self) -> RulesRevision {
        self.revision
    }

    /// Returns when the snapshot was observed by Candela.
    pub const fn observed_at(&self) -> MarketTimestamp {
        self.observed_at
    }

    /// Returns the exact minimum price movement.
    pub const fn price_increment(&self) -> PriceIncrement {
        self.price_increment
    }

    /// Returns the unit used by the quantity increment and minimum quantity.
    pub const fn quantity_unit(&self) -> &OrderQuantityUnit {
        &self.quantity_unit
    }

    /// Returns the exact minimum quantity movement in `quantity_unit`.
    pub const fn quantity_increment(&self) -> QuantityIncrement {
        self.quantity_increment
    }

    /// Returns the minimum quantity in `quantity_unit`.
    pub const fn minimum_quantity(&self) -> Option<MinimumQuantity> {
        self.minimum_quantity
    }

    /// Returns the optional minimum notional and its denomination.
    pub const fn minimum_notional(&self) -> Option<&MinimumNotional> {
        self.minimum_notional.as_ref()
    }

    /// Returns the normalized trading status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
}
