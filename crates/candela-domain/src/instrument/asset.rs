//! Stable identity and descriptive metadata for an economic asset.

use std::fmt;

use thiserror::Error;

use crate::market::AssetCode;
use crate::validation::is_valid_non_empty_trimmed_text;

/// Error returned when an asset identifier or display name is invalid.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum AssetError {
    /// The opaque asset identifier is empty or contains invalid whitespace.
    #[error("asset identifier must be non-empty and contain no surrounding or control whitespace")]
    InvalidId,
    /// The asset display name is empty or contains invalid whitespace.
    #[error(
        "asset display name must be non-empty and contain no surrounding or control whitespace"
    )]
    InvalidDisplayName,
}

/// Stable identity for an asset, independent of its ticker or display name.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AssetId(String);

impl AssetId {
    /// Creates an opaque asset identity.
    pub fn new(value: impl Into<String>) -> Result<Self, AssetError> {
        let value = value.into();
        if !is_valid_non_empty_trimmed_text(&value) {
            return Err(AssetError::InvalidId);
        }
        Ok(Self(value))
    }

    /// Returns the opaque identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Descriptive metadata for one canonically identified asset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Asset {
    id: AssetId,
    code: AssetCode,
    display_name: String,
}

impl Asset {
    /// Creates asset metadata with an explicit stable identity and canonical code.
    pub fn new(
        id: AssetId,
        code: AssetCode,
        display_name: impl Into<String>,
    ) -> Result<Self, AssetError> {
        let display_name = display_name.into();
        if !is_valid_non_empty_trimmed_text(&display_name) {
            return Err(AssetError::InvalidDisplayName);
        }
        Ok(Self {
            id,
            code,
            display_name,
        })
    }

    /// Returns the stable asset identity.
    pub const fn id(&self) -> &AssetId {
        &self.id
    }

    /// Returns the canonical ticker code.
    pub const fn code(&self) -> &AssetCode {
        &self.code
    }

    /// Returns the human-readable asset name.
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_identity_is_independent_of_ticker_and_name() {
        let asset = Asset::new(
            AssetId::new("asset:bitcoin").unwrap(),
            AssetCode::new("BTC").unwrap(),
            "Bitcoin",
        )
        .unwrap();

        assert_eq!(asset.id().as_str(), "asset:bitcoin");
        assert_eq!(asset.code().as_str(), "BTC");
        assert_eq!(asset.display_name(), "Bitcoin");
    }

    #[test]
    fn rejects_invalid_asset_metadata() {
        assert_eq!(AssetId::new(" "), Err(AssetError::InvalidId));
        assert_eq!(
            Asset::new(
                AssetId::new("asset:btc").unwrap(),
                AssetCode::new("BTC").unwrap(),
                " "
            ),
            Err(AssetError::InvalidDisplayName),
        );
    }
}
