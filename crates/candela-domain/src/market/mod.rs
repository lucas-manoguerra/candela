//! Exchange identity and normalized market-product classification.

mod asset_code;
mod derivative_market;
mod exchange;
mod market_product;
mod option_contract;

pub use asset_code::{AssetCode, AssetCodeError};
pub use derivative_market::{ContractKind, DerivativeMarket, MarginModel};
pub use exchange::Exchange;
pub use market_product::MarketProduct;
pub use option_contract::{
    DerivativeOptionType, OptionContractTerms, OptionExerciseStyle, OptionSettlementStyle,
    StrikePrice, StrikePriceError,
};
