use std::fmt;

use thiserror::Error;

use crate::validation::is_valid_non_empty_trimmed_text;

/// Error returned when an identifier is empty or contains invalid whitespace.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("identifier must be non-empty and contain no surrounding or control whitespace")]
pub struct IdentifierError;

fn validate_identifier(value: &str) -> Result<(), IdentifierError> {
    if !is_valid_non_empty_trimmed_text(value) {
        return Err(IdentifierError);
    }

    Ok(())
}

/// Stable, opaque identity for an instrument, independent of its ticker symbol.
///
/// The value is supplied by the application or an identity-resolution boundary;
/// this type does not prescribe a provider, exchange, or generation strategy.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct InstrumentId(String);

impl InstrumentId {
    /// Creates an instrument identity from a non-empty opaque value.
    pub fn new(value: impl Into<String>) -> Result<Self, IdentifierError> {
        let value = value.into();
        validate_identifier(&value)?;
        Ok(Self(value))
    }

    /// Returns the underlying opaque value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InstrumentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Identifier for a trading venue or marketplace.
///
/// Values are intentionally not restricted to MIC codes: integrations may use
/// exchange codes, provider-scoped venue identifiers, or other stable values.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct VenueId(String);

impl VenueId {
    /// Creates a venue identifier from a non-empty opaque value.
    pub fn new(value: impl Into<String>) -> Result<Self, IdentifierError> {
        let value = value.into();
        validate_identifier(&value)?;
        Ok(Self(value))
    }

    /// Returns the underlying opaque value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VenueId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
