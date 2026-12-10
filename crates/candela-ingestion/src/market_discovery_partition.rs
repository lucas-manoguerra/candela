//! Provider-neutral identity and requirement metadata for discovery query partitions.

use crate::MarketDiscoveryLifecycleCoverage;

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
    lifecycle_coverage: Option<MarketDiscoveryLifecycleCoverage>,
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

        Ok(Self {
            id,
            required,
            lifecycle_coverage: None,
        })
    }

    /// Declares the normalized lifecycle states this partition is intended to cover.
    ///
    /// This is caller-supplied intent, not verified provider evidence. An absent
    /// declaration means lifecycle coverage is unspecified.
    pub fn with_lifecycle_coverage(mut self, coverage: MarketDiscoveryLifecycleCoverage) -> Self {
        self.lifecycle_coverage = Some(coverage);
        self
    }

    /// Returns the exact caller-defined partition identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns whether this partition is required for traversal completion.
    pub const fn is_required(&self) -> bool {
        self.required
    }

    /// Returns the optional declared lifecycle-state coverage for this partition.
    pub fn lifecycle_coverage(&self) -> Option<&MarketDiscoveryLifecycleCoverage> {
        self.lifecycle_coverage.as_ref()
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
    use candela_domain::instrument::TradingStatus;

    #[test]
    fn preserves_opaque_identifier_and_required_flag() {
        let partition = MarketDiscoveryPartition::new("status:PreLaunch", true).unwrap();

        assert_eq!(partition.id(), "status:PreLaunch");
        assert!(partition.is_required());
        assert!(partition.lifecycle_coverage().is_none());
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

    #[test]
    fn attaches_lifecycle_coverage_without_changing_partition_identity() {
        let coverage = MarketDiscoveryLifecycleCoverage::new([
            TradingStatus::PreLaunch,
            TradingStatus::Trading,
        ])
        .unwrap();
        let partition = MarketDiscoveryPartition::new("bybit:linear:default", true)
            .unwrap()
            .with_lifecycle_coverage(coverage.clone());

        assert_eq!(partition.id(), "bybit:linear:default");
        assert!(partition.is_required());
        assert_eq!(partition.lifecycle_coverage(), Some(&coverage));
    }
}
