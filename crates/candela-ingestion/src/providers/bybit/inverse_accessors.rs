//! Public read-only accessors for Bybit Inverse instrument metadata.

use candela_domain::{
    instrument::{OrderQuantityUnit, Symbol, TradingStatus},
    market::AssetCode,
    market_data::{MarketTimestamp, Price},
};

use super::{
    BybitInverseContractKind, BybitInverseInstrument, BybitInverseLeverageFilter,
    BybitInverseLotSizeFilter, BybitInversePriceFilter, BybitInverseRiskParameters,
    BybitPreListingInfo,
};

impl BybitInverseInstrument {
    /// Returns the optional provider symbol ID.
    pub const fn symbol_id(&self) -> Option<u64> {
        self.symbol_id
    }
    /// Returns the exact exchange symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    /// Returns the base asset ticker.
    pub fn base_asset(&self) -> &AssetCode {
        &self.base_asset
    }
    /// Returns the quote asset ticker.
    pub fn quote_asset(&self) -> &AssetCode {
        &self.quote_asset
    }
    /// Returns the settlement asset when explicitly supplied.
    pub fn settlement_asset(&self) -> Option<&AssetCode> {
        self.settlement_asset.as_ref()
    }
    /// Returns the exact denomination of one inverse contract quantity.
    pub fn order_quantity_unit(&self) -> &OrderQuantityUnit {
        &self.order_quantity_unit
    }
    /// Returns the raw provider contract type.
    pub fn provider_contract_type(&self) -> &str {
        &self.provider_contract_type
    }
    /// Returns the conservatively normalized contract lifecycle kind.
    pub const fn contract_kind(&self) -> BybitInverseContractKind {
        self.contract_kind
    }
    /// Returns the original provider status.
    pub fn provider_status(&self) -> &str {
        &self.provider_status
    }
    /// Returns the normalized lifecycle status.
    pub const fn status(&self) -> TradingStatus {
        self.status
    }
    /// Returns the provider region/type classification.
    pub fn symbol_type(&self) -> Option<&str> {
        self.symbol_type.as_deref()
    }
    /// Returns the exact provider launch-time text.
    pub fn provider_launch_time(&self) -> Option<&str> {
        self.provider_launch_time.as_deref()
    }
    /// Returns the parsed UTC launch instant.
    pub const fn launch_time(&self) -> Option<MarketTimestamp> {
        self.launch_time
    }
    /// Returns the exact provider delivery-time text, including zero sentinel.
    pub fn provider_delivery_time(&self) -> Option<&str> {
        self.provider_delivery_time.as_deref()
    }
    /// Returns the parsed non-zero provider delivery instant.
    pub const fn delivery_time(&self) -> Option<MarketTimestamp> {
        self.delivery_time
    }
    /// Returns dated-futures expiry only when contract type and delivery time establish it.
    pub const fn expiry(&self) -> Option<MarketTimestamp> {
        self.expiry
    }
    /// Returns a perpetual delisting instant when the provider supplies one.
    pub const fn perpetual_delisting_time(&self) -> Option<MarketTimestamp> {
        self.perpetual_delisting_time
    }
    /// Returns the provider delivery fee rate.
    pub const fn delivery_fee_rate(&self) -> Option<Price> {
        self.delivery_fee_rate
    }
    /// Returns the raw price-scale value.
    pub fn price_scale(&self) -> Option<&str> {
        self.price_scale.as_deref()
    }
    /// Returns the leverage filter.
    pub fn leverage_filter(&self) -> Option<&BybitInverseLeverageFilter> {
        self.leverage_filter.as_ref()
    }
    /// Returns the price filter.
    pub fn price_filter(&self) -> Option<&BybitInversePriceFilter> {
        self.price_filter.as_ref()
    }
    /// Returns the lot-size filter.
    pub fn lot_size_filter(&self) -> Option<&BybitInverseLotSizeFilter> {
        self.lot_size_filter.as_ref()
    }
    /// Returns unified-margin trade support.
    pub const fn unified_margin_trade(&self) -> Option<bool> {
        self.unified_margin_trade
    }
    /// Returns funding interval in minutes.
    pub const fn funding_interval_minutes(&self) -> Option<u32> {
        self.funding_interval_minutes
    }
    /// Returns raw copy-trading capability.
    pub fn copy_trading(&self) -> Option<&str> {
        self.copy_trading.as_deref()
    }
    /// Returns the upper funding-rate limit.
    pub const fn upper_funding_rate(&self) -> Option<Price> {
        self.upper_funding_rate
    }
    /// Returns the lower funding-rate limit.
    pub const fn lower_funding_rate(&self) -> Option<Price> {
        self.lower_funding_rate
    }
    /// Returns the exchange display name.
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }
    /// Returns the full underlying asset name.
    pub fn full_name(&self) -> Option<&str> {
        self.full_name.as_deref()
    }
    /// Returns the provider market region.
    pub fn market_region(&self) -> Option<&str> {
        self.market_region.as_deref()
    }
    /// Returns the underlying native-market ticker.
    pub fn underlying_ticker(&self) -> Option<&str> {
        self.underlying_ticker.as_deref()
    }
    /// Returns provider tags in response order.
    pub fn tags(&self) -> &[String] {
        &self.tags
    }
    /// Returns whether unrealized-profit withdrawal is prohibited.
    pub const fn forbid_unrealized_profit_withdrawal(&self) -> Option<bool> {
        self.forbid_unrealized_profit_withdrawal
    }
    /// Returns price-limit risk parameters.
    pub fn risk_parameters(&self) -> Option<&BybitInverseRiskParameters> {
        self.risk_parameters.as_ref()
    }
    /// Returns the pre-listing flag.
    pub const fn is_pre_listing(&self) -> Option<bool> {
        self.is_pre_listing
    }
    /// Returns pre-market auction details when supplied.
    pub fn pre_listing_info(&self) -> Option<&BybitPreListingInfo> {
        self.pre_listing_info.as_ref()
    }
}
