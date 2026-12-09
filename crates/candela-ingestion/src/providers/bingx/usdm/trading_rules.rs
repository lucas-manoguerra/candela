//! BingX USDⓢ-M contract-specific trading rules.

use candela_domain::{
    instrument::MinimumQuantity,
    market_data::{Notional, Volume},
};
use serde_json::Value;

use super::{
    BingxUsdmParseError,
    parse::{
        decimal_field, integer_field, invalid, optional_decimal_text, optional_timestamp,
        response_code, string_field,
    },
};

/// Parsed BingX `GET /openApi/swap/v1/tradingRules` response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BingxUsdmTradingRules {
    provider_timestamp_ms: Option<u64>,
    minimum_quantity: MinimumQuantity,
    minimum_notional_usdt: Notional,
    maximum_open_orders: Option<u32>,
    protection_threshold: Option<String>,
    buy_maximum_price_ratio: Option<String>,
    buy_minimum_price_ratio: Option<String>,
    sell_maximum_price_ratio: Option<String>,
    sell_minimum_price_ratio: Option<String>,
    market_price_ratio: Option<String>,
}

impl BingxUsdmTradingRules {
    /// Parses the complete public trading-rules response.
    ///
    /// The HTTP request requires a current Unix-millisecond `timestamp`; this parser
    /// validates the response only and deliberately does not create request timestamps.
    pub fn parse(json: &str) -> Result<Self, BingxUsdmParseError> {
        let root: Value = serde_json::from_str(json)?;
        let code = response_code(&root)?;
        if code != "0" {
            return Err(BingxUsdmParseError::ApiError {
                code,
                message: string_field(&root, "msg")?.to_owned(),
            });
        }
        let data = root
            .get("data")
            .ok_or(BingxUsdmParseError::MissingField("data"))?;
        let minimum_coin = decimal_field::<Volume>(data, "minSizeCoin")?;
        let minimum_usdt = decimal_field::<Notional>(data, "minSizeUsd")?;
        let maximum_open_orders = match data.get("maxNumOrder") {
            None | Some(Value::Null) => None,
            _ => {
                let value = integer_field(data, "maxNumOrder")?;
                Some(u32::try_from(value).map_err(|_| invalid("maxNumOrder", value))?)
            }
        };
        Ok(Self {
            provider_timestamp_ms: optional_timestamp(&root, "timestamp")?,
            minimum_quantity: MinimumQuantity::new(minimum_coin),
            minimum_notional_usdt: minimum_usdt,
            maximum_open_orders,
            protection_threshold: optional_decimal_text(data, "protectionThreshold")?,
            buy_maximum_price_ratio: optional_decimal_text(data, "buyMaxPrice")?,
            buy_minimum_price_ratio: optional_decimal_text(data, "buyMinPrice")?,
            sell_maximum_price_ratio: optional_decimal_text(data, "sellMaxPrice")?,
            sell_minimum_price_ratio: optional_decimal_text(data, "sellMinPrice")?,
            market_price_ratio: optional_decimal_text(data, "marketRatio")?,
        })
    }

    /// Returns the response timestamp in Unix milliseconds, when supplied by BingX.
    pub const fn provider_timestamp_ms(&self) -> Option<u64> {
        self.provider_timestamp_ms
    }
    /// Returns the minimum order quantity in base-asset units.
    pub const fn minimum_quantity(&self) -> MinimumQuantity {
        self.minimum_quantity
    }
    /// Returns the minimum order notional denominated in USDT.
    pub const fn minimum_notional_usdt(&self) -> Notional {
        self.minimum_notional_usdt
    }
    /// Returns the provider's maximum number of open orders, when supplied.
    pub const fn maximum_open_orders(&self) -> Option<u32> {
        self.maximum_open_orders
    }
    /// Returns the spread protection threshold as exact provider decimal text.
    pub fn protection_threshold(&self) -> Option<&str> {
        self.protection_threshold.as_deref()
    }
    /// Returns the buy-side maximum price ratio as exact provider decimal text.
    pub fn buy_maximum_price_ratio(&self) -> Option<&str> {
        self.buy_maximum_price_ratio.as_deref()
    }
    /// Returns the buy-side minimum price ratio as exact provider decimal text.
    pub fn buy_minimum_price_ratio(&self) -> Option<&str> {
        self.buy_minimum_price_ratio.as_deref()
    }
    /// Returns the sell-side maximum price ratio as exact provider decimal text.
    pub fn sell_maximum_price_ratio(&self) -> Option<&str> {
        self.sell_maximum_price_ratio.as_deref()
    }
    /// Returns the sell-side minimum price ratio as exact provider decimal text.
    pub fn sell_minimum_price_ratio(&self) -> Option<&str> {
        self.sell_minimum_price_ratio.as_deref()
    }
    /// Returns the market-order price tolerance ratio as exact provider decimal text.
    pub fn market_price_ratio(&self) -> Option<&str> {
        self.market_price_ratio.as_deref()
    }
}
