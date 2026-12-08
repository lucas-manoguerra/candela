/// A supported exchange venue.
///
/// This is the initial provider set selected for Candela. Exchange-specific
/// protocol identifiers and symbol mappings belong in provider adapters.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Exchange {
    /// Binance exchange.
    Binance,
    /// OKX exchange.
    Okx,
    /// BingX exchange.
    Bingx,
    /// LBank exchange.
    Lbank,
    /// Bitunix exchange.
    Bitunix,
    /// Bybit exchange.
    Bybit,
}

impl Exchange {
    /// Returns the stable, lowercase Candela identifier for this exchange.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Binance => "binance",
            Self::Okx => "okx",
            Self::Bingx => "bingx",
            Self::Lbank => "lbank",
            Self::Bitunix => "bitunix",
            Self::Bybit => "bybit",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_stable_ids_for_the_initial_exchange_set() {
        let exchanges = [
            (Exchange::Binance, "binance"),
            (Exchange::Okx, "okx"),
            (Exchange::Bingx, "bingx"),
            (Exchange::Lbank, "lbank"),
            (Exchange::Bitunix, "bitunix"),
            (Exchange::Bybit, "bybit"),
        ];

        for (exchange, identifier) in exchanges {
            assert_eq!(exchange.as_str(), identifier);
        }
    }
}
