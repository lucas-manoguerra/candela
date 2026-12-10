//! Provider-neutral identity and requirement metadata for discovery query partitions.

/// One explicitly declared query partition within a market discovery scope.
///
/// The identifier is an opaque, caller-defined stable key for a provider-specific
/// query partition (for example, a lifecycle-state filter). Its meaning and wire
/// representation remain provider-owned; no universal lifecycle-state taxonomy
/// is implied. Required partitions must complete before traversal can be declared
/// complete, but completing them does not prove full-market coverage or snapshot
/// consistency.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MarketDiscoveryPartition {
    id: String,
    required: bool,
}

impl MarketDiscoveryPartition {
    /// Creates a partition with a non-empty, caller-defined stable identifier.
    ///
    /// The identifier is preserved exactly and is not trimmed or normalized.
    pub fn new(
        id: impl Into<String>,
        required: bool,
    ) -> Result<Self, MarketDiscoveryPartitionError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(MarketDiscoveryPartitionError::EmptyId);
        }

        Ok(Self { id, required })
    }

    /// Returns the exact caller-defined partition identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns whether this partition is required for traversal completion.
    pub const fn is_required(&self) -> bool {
        self.required
    }
}

/// Validation failure when declaring a market discovery partition.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryPartitionError {
    /// The caller supplied an empty or whitespace-only partition identifier.
    #[error("market discovery partition identifier must not be empty")]
    EmptyId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_opaque_identifier_and_required_flag() {
        let partition = MarketDiscoveryPartition::new("status:PreLaunch", true).unwrap();

        assert_eq!(partition.id(), "status:PreLaunch");
        assert!(partition.is_required());
    }

    #[test]
    fn supports_optional_partitions() {
        let partition = MarketDiscoveryPartition::new("provider:extended-metadata", false).unwrap();

        assert_eq!(partition.id(), "provider:extended-metadata");
        assert!(!partition.is_required());
    }

    #[test]
    fn rejects_empty_or_whitespace_only_identifiers() {
        assert_eq!(
            MarketDiscoveryPartition::new("", true),
            Err(MarketDiscoveryPartitionError::EmptyId)
        );
        assert_eq!(
            MarketDiscoveryPartition::new(" \t\n", true),
            Err(MarketDiscoveryPartitionError::EmptyId)
        );
    }

    #[test]
    fn preserves_identifier_without_normalization() {
        let partition = MarketDiscoveryPartition::new(" status:Trading ", true).unwrap();

        assert_eq!(partition.id(), " status:Trading ");
    }
}
