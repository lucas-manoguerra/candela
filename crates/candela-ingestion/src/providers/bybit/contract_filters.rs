//! Category-independent Bybit contract filter value types and validation.

use candela_domain::{
    instrument::{MinimumQuantity, PriceIncrement, QuantityIncrement},
    market_data::{Notional, Price, Volume},
};
use serde_json::Value;

use super::{
    BybitContractParseError, invalid,
    parse::{decimal, optional_decimal, optional_decimal_text},
};

/// Exact leverage constraints from Bybit's leverage filter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BybitContractLeverageFilter {
    /// Minimum leverage.
    pub minimum: Price,
    /// Maximum leverage.
    pub maximum: Price,
    /// Leverage adjustment step.
    pub step: Price,
}

impl BybitContractLeverageFilter {
    pub(crate) fn parse(value: &Value) -> Result<Self, BybitContractParseError> {
        let minimum = decimal::<Price>(value, "minLeverage")?;
        let maximum = decimal::<Price>(value, "maxLeverage")?;
        let step = decimal::<Price>(value, "leverageStep")?;
        if !minimum.is_positive() || maximum < minimum || !step.is_positive() {
            return Err(invalid(
                "leverageFilter",
                format!("{minimum}/{maximum}/{step}"),
            ));
        }
        Ok(Self {
            minimum,
            maximum,
            step,
        })
    }
}

/// Exact price bounds and increment from Bybit's price filter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BybitContractPriceFilter {
    /// Minimum price, if supplied.
    pub minimum: Option<Price>,
    /// Maximum price, if supplied.
    pub maximum: Option<Price>,
    /// Positive price tick.
    pub tick_size: PriceIncrement,
}

impl BybitContractPriceFilter {
    pub(crate) fn parse(value: &Value) -> Result<Self, BybitContractParseError> {
        let minimum = optional_decimal(value, "minPrice")?;
        let maximum = optional_decimal(value, "maxPrice")?;
        if minimum.zip(maximum).is_some_and(|(min, max)| max < min) {
            return Err(invalid("priceFilter", "maximum below minimum"));
        }
        let tick = decimal(value, "tickSize")?;
        Ok(Self {
            minimum,
            maximum,
            tick_size: PriceIncrement::new(tick).map_err(|_| invalid("tickSize", tick))?,
        })
    }
}

/// Bybit derivative native-quantity constraints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BybitContractLotSizeFilter {
    /// Minimum native order quantity.
    pub minimum_quantity: MinimumQuantity,
    /// Maximum limit/post-only quantity.
    pub maximum_order_quantity: Option<Volume>,
    /// Maximum market-order quantity.
    pub maximum_market_order_quantity: Option<Volume>,
    /// Quantity step in the provider-native order unit.
    pub quantity_step: QuantityIncrement,
    /// Minimum notional without an assumed denomination.
    pub minimum_notional: Option<Notional>,
    /// Deprecated post-only maximum order quantity.
    pub deprecated_post_only_maximum_order_quantity: Option<Volume>,
}

impl BybitContractLotSizeFilter {
    pub(crate) fn parse(value: &Value) -> Result<Self, BybitContractParseError> {
        let minimum = decimal(value, "minOrderQty")?;
        let step = decimal(value, "qtyStep")?;
        Ok(Self {
            minimum_quantity: MinimumQuantity::new(minimum),
            maximum_order_quantity: optional_decimal(value, "maxOrderQty")?,
            maximum_market_order_quantity: optional_decimal(value, "maxMktOrderQty")?,
            quantity_step: QuantityIncrement::new(step).map_err(|_| invalid("qtyStep", step))?,
            minimum_notional: optional_decimal(value, "minNotionalValue")?,
            deprecated_post_only_maximum_order_quantity: optional_decimal(
                value,
                "postOnlyMaxOrderQty",
            )?,
        })
    }
}

/// Bybit derivative price-limit ratios.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitContractRiskParameters {
    /// Ratio X, retained as exact provider decimal text.
    pub price_limit_ratio_x: Option<String>,
    /// Ratio Y, retained as exact provider decimal text.
    pub price_limit_ratio_y: Option<String>,
}

impl BybitContractRiskParameters {
    pub(crate) fn parse(value: &Value) -> Result<Self, BybitContractParseError> {
        Ok(Self {
            price_limit_ratio_x: optional_decimal_text::<Price>(value, "priceLimitRatioX")?,
            price_limit_ratio_y: optional_decimal_text::<Price>(value, "priceLimitRatioY")?,
        })
    }
}
