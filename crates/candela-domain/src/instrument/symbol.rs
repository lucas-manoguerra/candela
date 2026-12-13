use std::fmt;

use super::IdentifierError;

use crate::validation::is_valid_non_empty_trimmed_text;

/// A market-facing instrument symbol, preserved exactly as supplied.
///
/// Symbols are not globally unique and must not be used as instrument identity.
/// Case and punctuation are preserved because their interpretation belongs to
/// the relevant venue or market-data integration.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Symbol(String);

impl Symbol {
    /// Creates a symbol that is non-empty and has no surrounding/control whitespace.
    pub fn new(value: impl Into<String>) -> Result<Self, IdentifierError> {
        let value = value.into();
        if !is_valid_non_empty_trimmed_text(&value) {
            return Err(IdentifierError);
        }

        Ok(Self(value))
    }

    /// Returns the exact symbol string, without normalization.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
