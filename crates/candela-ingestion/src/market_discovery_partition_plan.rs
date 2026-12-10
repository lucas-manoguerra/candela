//! Validated declaration of the query partitions in a market discovery plan.

use std::collections::BTreeSet;

use crate::MarketDiscoveryPartition;

/// A non-empty, duplicate-free set of declared market discovery partitions.
///
/// The plan preserves declaration order. It describes which query partitions
/// are expected and which are required; it does not track request execution,
/// prove lifecycle-state coverage, or establish snapshot consistency.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoveryPartitionPlan {
    partitions: Vec<MarketDiscoveryPartition>,
}

impl MarketDiscoveryPartitionPlan {
    /// Creates a plan from a non-empty collection of uniquely identified partitions.
    ///
    /// Duplicate identifiers are rejected even when their required flags differ.
    pub fn new(
        partitions: impl IntoIterator<Item = MarketDiscoveryPartition>,
    ) -> Result<Self, MarketDiscoveryPartitionPlanError> {
        let mut declared_ids = BTreeSet::new();
        let mut collected = Vec::new();

        for partition in partitions {
            if !declared_ids.insert(partition.id().to_owned()) {
                return Err(MarketDiscoveryPartitionPlanError::DuplicateId(
                    partition.id().to_owned(),
                ));
            }
            collected.push(partition);
        }

        if collected.is_empty() {
            return Err(MarketDiscoveryPartitionPlanError::Empty);
        }

        Ok(Self {
            partitions: collected,
        })
    }

    /// Returns all declared partitions in their original declaration order.
    pub fn partitions(&self) -> &[MarketDiscoveryPartition] {
        &self.partitions
    }

    /// Iterates over the partitions that must complete for traversal completion.
    pub fn required_partitions(&self) -> impl Iterator<Item = &MarketDiscoveryPartition> {
        self.partitions
            .iter()
            .filter(|partition| partition.is_required())
    }
}

/// Validation failure when constructing a market discovery partition plan.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryPartitionPlanError {
    /// The plan contains no query partitions.
    #[error("market discovery partition plan must contain at least one partition")]
    Empty,
    /// Two or more declarations use the same partition identifier.
    #[error("market discovery partition identifier is duplicated: {0}")]
    DuplicateId(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partition(id: &str, required: bool) -> MarketDiscoveryPartition {
        MarketDiscoveryPartition::new(id, required).unwrap()
    }

    #[test]
    fn preserves_declaration_order() {
        let plan = MarketDiscoveryPartitionPlan::new([
            partition("status:Trading", true),
            partition("status:PreLaunch", true),
            partition("provider:extended", false),
        ])
        .unwrap();

        assert_eq!(
            plan.partitions()
                .iter()
                .map(MarketDiscoveryPartition::id)
                .collect::<Vec<_>>(),
            ["status:Trading", "status:PreLaunch", "provider:extended"]
        );
        assert_eq!(plan.partitions().len(), 3);
    }

    #[test]
    fn exposes_only_required_partitions_for_traversal_completion() {
        let plan = MarketDiscoveryPartitionPlan::new([
            partition("status:Trading", true),
            partition("status:PreLaunch", true),
            partition("provider:extended", false),
        ])
        .unwrap();

        assert_eq!(
            plan.required_partitions()
                .map(MarketDiscoveryPartition::id)
                .collect::<Vec<_>>(),
            ["status:Trading", "status:PreLaunch"]
        );
    }

    #[test]
    fn rejects_empty_plans() {
        assert_eq!(
            MarketDiscoveryPartitionPlan::new([]),
            Err(MarketDiscoveryPartitionPlanError::Empty)
        );
    }

    #[test]
    fn rejects_duplicate_ids_even_when_requirement_differs() {
        assert_eq!(
            MarketDiscoveryPartitionPlan::new([
                partition("status:Trading", true),
                partition("status:Trading", false),
            ]),
            Err(MarketDiscoveryPartitionPlanError::DuplicateId(
                "status:Trading".to_owned()
            ))
        );
    }
}
