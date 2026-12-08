//! Exchange identity and normalized market-product classification.

mod asset_code;
mod derivative_market;
mod exchange;
mod market_product;

pub use asset_code::{AssetCode, AssetCodeError};
pub use derivative_market::{ContractKind, DerivativeMarket, MarginModel};
pub use exchange::Exchange;
pub use market_product::MarketProduct;
