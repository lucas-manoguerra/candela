//! Canonical snapshot-coordinator construction for Bybit V5 Inverse discovery.

use candela_domain::market::Exchange;
use thiserror::Error;

use crate::{
    MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope,
    MarketDiscoveryEffectiveQueryScopeError, MarketDiscoveryLifecycleCoverage,
    MarketDiscoveryLifecycleCoverageError, MarketDiscoveryMarketFamily,
    MarketDiscoveryPartitionPlan, MarketDiscoveryQueryDescriptor,
    MarketDiscoveryQueryDescriptorError, MarketDiscoveryQueryParameter,
    MarketDiscoveryQueryParameterError, MarketDiscoveryScope, MarketDiscoverySnapshotCoordinator,
};

use super::{
    inverse_partition_plan::{self, BybitInversePartitionPlanError},
    inverse_query::BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
};

/// Builds the canonical Bybit Inverse snapshot coordinator.
///
/// The coordinator binds the six required provider lifecycle partitions to the
/// Inverse instruments-info operation and its fixed, non-secret query parameters.
/// Expected canonical lifecycle states are derived from partition declarations
/// in stable first-seen order. This does not claim that the provider filters are
/// an exhaustive lifecycle universe or establish snapshot consistency.
pub fn snapshot_coordinator()
-> Result<MarketDiscoverySnapshotCoordinator, BybitInverseSnapshotCoordinatorError> {
    let plan = inverse_partition_plan::partition_plan()?;
    let descriptor = query_descriptor()?;
    let expected_lifecycle_states = expected_lifecycle_coverage(&plan)?;

    Ok(MarketDiscoverySnapshotCoordinator::new(
        descriptor,
        &plan,
        expected_lifecycle_states,
        None,
    ))
}

fn query_descriptor() -> Result<MarketDiscoveryQueryDescriptor, BybitInverseSnapshotCoordinatorError>
{
    let scope = MarketDiscoveryScope::new(
        Exchange::Bybit,
        MarketDiscoveryMarketFamily::InverseDerivatives,
        MarketDiscoveryCoverage::Filtered,
    );
    let effective_scope = MarketDiscoveryEffectiveQueryScope::new(
        scope,
        [
            MarketDiscoveryQueryParameter::new("category", "inverse")?,
            MarketDiscoveryQueryParameter::new("limit", "1000")?,
        ],
    )?;

    Ok(MarketDiscoveryQueryDescriptor::new(
        BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
        effective_scope,
    )?)
}

fn expected_lifecycle_coverage(
    plan: &MarketDiscoveryPartitionPlan,
) -> Result<MarketDiscoveryLifecycleCoverage, BybitInverseSnapshotCoordinatorError> {
    let mut states = Vec::new();

    for partition in plan.required_partitions() {
        if let Some(coverage) = partition.lifecycle_coverage() {
            for state in coverage.states() {
                if !states.contains(state) {
                    states.push(*state);
                }
            }
        }
    }

    Ok(MarketDiscoveryLifecycleCoverage::new(states)?)
}

/// Failure while composing the canonical Bybit Inverse snapshot coordinator.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BybitInverseSnapshotCoordinatorError {
    /// The provider lifecycle partition plan could not be constructed.
    #[error("invalid Bybit Inverse partition plan: {0}")]
    PartitionPlan(#[from] BybitInversePartitionPlanError),
    /// A fixed query parameter declaration was invalid.
    #[error("invalid Bybit Inverse query parameter: {0}")]
    QueryParameter(#[from] MarketDiscoveryQueryParameterError),
    /// The effective query scope could not be constructed.
    #[error("invalid Bybit Inverse effective query scope: {0}")]
    EffectiveQueryScope(#[from] MarketDiscoveryEffectiveQueryScopeError),
    /// The stable provider operation descriptor could not be constructed.
    #[error("invalid Bybit Inverse query descriptor: {0}")]
    QueryDescriptor(#[from] MarketDiscoveryQueryDescriptorError),
    /// The derived canonical lifecycle coverage was invalid.
    #[error("invalid Bybit Inverse lifecycle coverage: {0}")]
    LifecycleCoverage(#[from] MarketDiscoveryLifecycleCoverageError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MarketDiscoveryPartitionPlanExecutionStatus,
        providers::bybit::inverse_query::BybitInverseInstrumentsPageQuery,
    };
    use candela_domain::instrument::TradingStatus;

    #[test]
    fn binds_the_inverse_operation_to_its_exact_filtered_scope_and_parameters() {
        let coordinator = snapshot_coordinator().unwrap();
        let descriptor = coordinator.descriptor();
        let effective = descriptor.effective_scope();

        assert_eq!(
            descriptor.operation_id(),
            BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID
        );
        assert_eq!(
            effective.scope(),
            MarketDiscoveryScope::new(
                Exchange::Bybit,
                MarketDiscoveryMarketFamily::InverseDerivatives,
                MarketDiscoveryCoverage::Filtered,
            )
        );
        assert_eq!(effective.parameter("category"), Some("inverse"));
        assert_eq!(effective.parameter("limit"), Some("1000"));
        assert_eq!(effective.parameters().len(), 2);
    }

    #[test]
    fn exposes_all_required_partitions_in_provider_order() {
        let coordinator = snapshot_coordinator().unwrap();
        let partitions = coordinator.partitions();

        assert_eq!(partitions.len(), 6);
        assert!(
            partitions
                .iter()
                .all(|partition| partition.partition().is_required())
        );
        assert_eq!(
            partitions
                .iter()
                .map(|partition| partition.partition().id())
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
    fn every_prepared_partition_request_is_accepted_by_the_inverse_page_query() {
        let coordinator = snapshot_coordinator().unwrap();

        for partition in coordinator.partitions() {
            let request = coordinator
                .prepare_page_request(partition.partition().id())
                .unwrap();

            let query = BybitInverseInstrumentsPageQuery::from_prepared(&request).unwrap();
            assert_eq!(
                query.status().as_query_value(),
                partition.partition().id().strip_prefix("status:").unwrap()
            );
        }
    }

    #[test]
    fn derives_unique_expected_lifecycle_states_without_claiming_exhaustiveness() {
        let coordinator = snapshot_coordinator().unwrap();
        let assessment = coordinator.assess_snapshot();
        let coverage = assessment.lifecycle_coverage();

        assert_eq!(
            coverage.declared_states(),
            &[
                TradingStatus::PreLaunch,
                TradingStatus::Trading,
                TradingStatus::Suspended,
                TradingStatus::Delisted,
            ]
        );
        assert_eq!(
            coverage.evidence_recorded_states(),
            coverage.declared_states()
        );
        assert!(coverage.expected_states_not_declared().is_empty());
        assert!(coverage.expected_states_without_evidence().is_empty());
        assert!(coverage.required_partitions_without_coverage().is_empty());
        assert!(coverage.required_partitions_without_evidence().is_empty());
        assert_eq!(
            assessment.traversal_status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
        assert!(assessment.consistency_evidence().is_none());
    }
}
