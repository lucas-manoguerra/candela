use std::fmt;

use candela_domain::market_data::TradeSourceId;
use thiserror::Error;

/// Error returned when a provider message identifier is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum ProviderMessageIdError {
    /// The identifier is empty, untrimmed, or contains control characters.
    #[error(
        "provider message identifier must be non-empty, trimmed, and contain no control characters"
    )]
    InvalidIdentifier,
}

/// Opaque identifier assigned to one delivered provider message.
///
/// This identifies a message delivery/update, not the logical trade execution.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ProviderMessageId(String);

impl ProviderMessageId {
    /// Creates a provider message identifier from non-empty trimmed text.
    pub fn new(value: impl Into<String>) -> Result<Self, ProviderMessageIdError> {
        let value = value.into();
        if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
            return Err(ProviderMessageIdError::InvalidIdentifier);
        }
        Ok(Self(value))
    }

    /// Returns the opaque provider message identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProviderMessageId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Stable provider/feed-scoped key for deduplicating one delivered message.
///
/// The source namespace must remain stable across process restarts. The message
/// identifier is distinct from an external execution identifier.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ProviderMessageKey {
    source_id: TradeSourceId,
    message_id: ProviderMessageId,
}

impl ProviderMessageKey {
    /// Creates a provider message key from its stable source namespace and message ID.
    pub const fn new(source_id: TradeSourceId, message_id: ProviderMessageId) -> Self {
        Self {
            source_id,
            message_id,
        }
    }

    /// Returns the provider/feed namespace.
    pub const fn source_id(&self) -> &TradeSourceId {
        &self.source_id
    }

    /// Returns the provider-assigned message identifier.
    pub const fn message_id(&self) -> &ProviderMessageId {
        &self.message_id
    }
}

/// Durable disposition of an ingested provider message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IngestedTradeDisposition {
    /// A new canonical lifecycle event and its provider message key were committed.
    Appended,
    /// The provider message key was already recorded with identical event content.
    DuplicateMessage,
    /// A different provider message key referred to an already-journaled identical event.
    DuplicateEvent,
}
