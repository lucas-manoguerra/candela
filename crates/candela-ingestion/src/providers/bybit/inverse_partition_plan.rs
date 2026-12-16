//! Canonical lifecycle partition plan for Bybit V5 Inverse instrument discovery.

use thiserror::Error;

use crate::{
    MarketDiscoveryLifecycleCoverage, MarketDiscoveryLifecycleCoverageError,
    MarketDiscoveryLifecycleCoverageEvidence, MarketDiscoveryLifecycleCoverageEvidenceBasis,
    MarketDiscoveryLifecycleCoverageEvidenceError, MarketDiscoveryPartition,
    MarketDiscoveryPartitionError, MarketDiscoveryPartitionPlan, MarketDiscoveryPartitionPlanError,
};

use super::{contract_common::normalize_status, inverse_query::BybitInverseInstrumentStatus};

/// Documentation reference for Bybit's explicit Inverse instrument status filter.
pub const BYBIT_INVERSE_STATUS_FILTER_SOURCE: &str =
    "https://bybit-exchange.github.io/docs/v5/market/instrument#status";

/// Builds the required Bybit Inverse lifecycle partitions in stable provider order.
///
/// Each provider status is mapped through the existing canonical Bybit status
/// normalizer and carries `DocumentedLifecycleFilter` provenance. The provider
/// documentation describes these filter values, but this plan deliberately does
/// not claim that the list is an exhaustive lifecycle universe. Completing every
/// partition therefore establishes traversal of this declared plan only.
pub fn partition_plan() -> Result<MarketDiscoveryPartitionPlan, BybitInversePartitionPlanError> {
    let statuses = [
        BybitInverseInstrumentStatus::PreLaunch,
        BybitInverseInstrumentStatus::Trading,
        BybitInverseInstrumentStatus::PendingOpen,
        BybitInverseInstrumentStatus::Settling,
        BybitInverseInstrumentStatus::Delivering,
        BybitInverseInstrumentStatus::Closed,
    ];

    let partitions = statuses.into_iter().map(
        |provider_status| -> Result<MarketDiscoveryPartition, BybitInversePartitionPlanError> {
            let coverage = MarketDiscoveryLifecycleCoverage::new([normalize_status(
                provider_status.as_query_value(),
            )])?;
            let evidence = MarketDiscoveryLifecycleCoverageEvidence::new(
                coverage,
                MarketDiscoveryLifecycleCoverageEvidenceBasis::DocumentedLifecycleFilter,
                BYBIT_INVERSE_STATUS_FILTER_SOURCE,
            )?;
            Ok(MarketDiscoveryPartition::new(
                format!("status:{}", provider_status.as_query_value()),
                true,
            )?
            .with_lifecycle_coverage_evidence(evidence))
        },
    );

    MarketDiscoveryPartitionPlan::new(partitions.collect::<Result<Vec<_>, _>>()?)
        .map_err(Into::into)
}

/// Failure while constructing the fixed Bybit Inverse lifecycle partition plan.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BybitInversePartitionPlanError {
    /// A canonical lifecycle coverage declaration was invalid.
    #[error("invalid Bybit Inverse lifecycle coverage: {0}")]
    LifecycleCoverage(#[from] MarketDiscoveryLifecycleCoverageError),
    /// Lifecycle evidence provenance was invalid.
    #[error("invalid Bybit Inverse lifecycle evidence: {0}")]
    Evidence(#[from] MarketDiscoveryLifecycleCoverageEvidenceError),
    /// A provider partition declaration was invalid.
    #[error("invalid Bybit Inverse partition: {0}")]
    Partition(#[from] MarketDiscoveryPartitionError),
    /// The resulting partition plan was invalid.
    #[error("invalid Bybit Inverse partition plan: {0}")]
    Plan(#[from] MarketDiscoveryPartitionPlanError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use candela_domain::instrument::TradingStatus;

    #[test]
    fn declares_all_six_provider_status_filters_as_required_partitions() {
        let plan = partition_plan().unwrap();

        assert_eq!(plan.partitions().len(), 6);
        assert_eq!(plan.required_partitions().count(), 6);
        assert_eq!(
            plan.partitions()
                .iter()
                .map(MarketDiscoveryPartition::id)
                .collect::<Vec<_>>(),
            [
                "status:PreLaunch",
                "status:Trading",
                "status:PendingOpen",
                "status:Settling",
                "status:Delivering",
                "status:Closed",
            ]
        );
    }

    #[test]
    fn maps_provider_statuses_to_existing_canonical_lifecycle_states() {
        let plan = partition_plan().unwrap();
        let actual = plan
            .partitions()
            .iter()
            .map(|partition| {
                (
                    partition.id(),
                    partition.lifecycle_coverage().unwrap().states(),
                )
            })
            .collect::<Vec<_>>();

        assert_eq!(
            actual[0],
            ("status:PreLaunch", &[TradingStatus::PreLaunch][..])
        );
        assert_eq!(actual[1], ("status:Trading", &[TradingStatus::Trading][..]));
        assert_eq!(
            actual[2],
            ("status:PendingOpen", &[TradingStatus::PreLaunch][..])
        );
        assert_eq!(
            actual[3],
            ("status:Settling", &[TradingStatus::Suspended][..])
        );
        assert_eq!(
            actual[4],
            ("status:Delivering", &[TradingStatus::Suspended][..])
        );
        assert_eq!(actual[5], ("status:Closed", &[TradingStatus::Delisted][..]));
    }

    #[test]
    fn records_filter_provenance_without_claiming_exhaustive_lifecycle_universe() {
        let plan = partition_plan().unwrap();

        for partition in plan.partitions() {
            let evidence = partition.lifecycle_coverage_evidence().unwrap();
            assert_eq!(
                evidence.basis(),
                MarketDiscoveryLifecycleCoverageEvidenceBasis::DocumentedLifecycleFilter
            );
            assert_eq!(
                evidence.source_reference(),
                BYBIT_INVERSE_STATUS_FILTER_SOURCE
            );
            assert!(!evidence.basis().asserts_exhaustive_lifecycle_universe());
        }
    }
}
