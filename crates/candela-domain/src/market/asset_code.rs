use std::fmt;

use thiserror::Error;

/// Error returned when an asset code is not a canonical ASCII ticker.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum AssetCodeError {
    /// The code is empty or longer than the supported bound.
    #[error("asset code must contain between 1 and 20 ASCII characters")]
    InvalidLength,
    /// The code contains characters outside uppercase ASCII letters and digits.
    #[error("asset code must contain only uppercase ASCII letters and digits")]
    InvalidCharacters,
}

/// Canonical asset ticker used for margin and settlement denomination.
///
/// Provider-specific aliases must be normalized by the provider adapter before
/// constructing this type; the domain deliberately does not guess equivalence.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AssetCode(String);

impl AssetCode {
    /// Creates an asset code from 1-20 uppercase ASCII letters or digits.
    pub fn new(value: impl Into<String>) -> Result<Self, AssetCodeError> {
        let value = value.into();
        if value.is_empty() || value.len() > 20 {
            return Err(AssetCodeError::InvalidLength);
        }
        if !value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        {
            return Err(AssetCodeError::InvalidCharacters);
        }
        Ok(Self(value))
    }

    /// Returns the canonical ticker.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_canonical_asset_tickers() {
        for ticker in ["BTC", "USDT", "USDC", "1000PEPE"] {
            assert_eq!(AssetCode::new(ticker).unwrap().as_str(), ticker);
        }
    }

    #[test]
    fn rejects_empty_oversized_or_noncanonical_tickers() {
        assert_eq!(AssetCode::new(""), Err(AssetCodeError::InvalidLength));
        assert_eq!(
            AssetCode::new("A".repeat(21)),
            Err(AssetCodeError::InvalidLength)
        );
        for ticker in ["btc", "USD-T", "USDT ", concat!("US", "\u{FF24}", "T")] {
            assert_eq!(
                AssetCode::new(ticker),
                Err(AssetCodeError::InvalidCharacters)
            );
        }
    }
}
