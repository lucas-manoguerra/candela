//! Explicit exchange-scoped references to canonical asset identities.

use std::fmt;

use crate::market::Exchange;
use crate::validation::is_valid_non_empty_trimmed_text;

use super::IdentifierError;

/// An exchange-scoped asset reference supplied by an exchange adapter.
///
/// The opaque reference may be a native asset ID or a provider-defined composite
/// key. Adapters must include any disambiguating context available from the
/// source (for example, a network) rather than assuming a ticker is globally
/// unique. Candela never infers equivalence from this value.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ExchangeAssetReference {
    exchange: Exchange,
    reference: String,
}

impl ExchangeAssetReference {
    /// Creates an exact exchange-scoped reference from a non-empty opaque value.
    pub fn new(exchange: Exchange, reference: impl Into<String>) -> Result<Self, IdentifierError> {
        let reference = reference.into();
        if !is_valid_non_empty_trimmed_text(&reference) {
            return Err(IdentifierError);
        }
        Ok(Self {
            exchange,
            reference,
        })
    }

    /// Returns the exchange that owns this reference namespace.
    pub const fn exchange(&self) -> Exchange {
        self.exchange
    }

    /// Returns the exact opaque reference supplied by the adapter.
    pub fn as_str(&self) -> &str {
        &self.reference
    }
}

impl fmt::Display for ExchangeAssetReference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.exchange.as_str(), self.reference)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_is_scoped_to_its_exchange_and_preserves_opaque_value() {
        let binance = ExchangeAssetReference::new(Exchange::Binance, "BTC").unwrap();
        let okx = ExchangeAssetReference::new(Exchange::Okx, "BTC").unwrap();

        assert_ne!(binance, okx);
        assert_eq!(binance.exchange(), Exchange::Binance);
        assert_eq!(binance.as_str(), "BTC");
    }

    #[test]
    fn rejects_empty_or_surrounding_whitespace() {
        assert_eq!(
            ExchangeAssetReference::new(Exchange::Binance, ""),
            Err(IdentifierError)
        );
        assert_eq!(
            ExchangeAssetReference::new(Exchange::Binance, " BTC"),
            Err(IdentifierError)
        );
    }
}
