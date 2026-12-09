//! Public read-only accessors for Bybit Options instrument metadata.

use candela_domain::{
    instrument::{OrderQuantityUnit, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Price},
};

use super::{
    BybitOptionInstrument, BybitOptionLotSizeFilter, BybitOptionPriceFilter, BybitOptionType,
};

impl BybitOptionInstrument {
    /// Returns the optional provider symbol ID.
    pub const fn symbol_id(&self) -> Option<u64> {
        self.symbol_id
    }

    /// Returns the exact exchange symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }

    /// Returns the underlying/base asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }

    /// Returns the quote asset ticker.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }

    /// Returns the explicitly supplied settlement asset.
    pub fn settlement_asset(&self) -> Option<&AssetCode> {
        self.settlement_asset.as_ref()
    }

    /// Returns the raw provider Options type.
    pub fn provider_options_type(&self) -> &str {
        &self.provider_options_type
    }

    /// Returns the normalized call/put classification.
    pub const fn option_type(&self) -> BybitOptionType {
        self.option_type
    }

    /// Returns the strike parsed from a recognized Bybit symbol format.
    pub const fn strike_price(&self) -> Option<Price> {
        self.strike_price
    }

    /// Returns the exact provider launch-time text.
    pub fn provider_launch_time(&self) -> Option<&str> {
        self.provider_launch_time.as_deref()
    }

    /// Returns the parsed UTC launch instant.
    pub const fn launch_time(&self) -> Option<MarketTimestamp> {
        self.launch_time
    }

    /// Returns the exact provider expiry timestamp text.
    pub fn provider_delivery_time(&self) -> &str {
        &self.provider_delivery_time
    }

    /// Returns the parsed UTC expiration instant.
    pub const fn expiry(&self) -> MarketTimestamp {
        self.expiry
    }

    /// Returns the original provider lifecycle status.
    pub fn provider_status(&self) -> &str {
        &self.provider_status
    }

    /// Returns the conservative normalized lifecycle status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }

    /// Returns the provider delivery fee rate.
    pub const fn delivery_fee_rate(&self) -> Option<Price> {
        self.delivery_fee_rate
    }

    /// Returns the exact price filter.
    pub fn price_filter(&self) -> Option<&BybitOptionPriceFilter> {
        self.price_filter.as_ref()
    }

    /// Returns the exact native-quantity filter.
    pub fn lot_size_filter(&self) -> Option<&BybitOptionLotSizeFilter> {
        self.lot_size_filter.as_ref()
    }

    /// Returns the exchange display name.
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }

    /// Returns the denomination of order quantities; Bybit Options use the underlying asset.
    pub fn order_quantity_unit(&self) -> &OrderQuantityUnit {
        &self.order_quantity_unit
    }
}
