//! Independent diagnostic assessment of a market discovery snapshot.

use crate::{
    MarketDiscoveryLifecycleCoverage, MarketDiscoveryLifecycleCoverageAssessment,
    MarketDiscoveryPartitionPlanExecution, MarketDiscoveryPartitionPlanExecutionStatus,
    MarketDiscoveryScope, MarketDiscoverySnapshotConsistencyEvidence,
};

/// Independent observations about traversal, requested scope, and consistency.
///
/// This report deliberately has no aggregate completeness flag. The scope is
/// the caller's declaration and must describe the same query represented by the
/// partition plan. Lifecycle coverage is a diagnostic union of caller-supplied
/// declarations and provenance records. Consistency evidence is also
/// caller-supplied and is not independently verified.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoverySnapshotAssessment {
    scope: MarketDiscoveryScope,
    traversal_status: MarketDiscoveryPartitionPlanExecutionStatus,
    lifecycle_coverage: MarketDiscoveryLifecycleCoverageAssessment,
    consistency_evidence: Option<MarketDiscoverySnapshotConsistencyEvidence>,
}

impl MarketDiscoverySnapshotAssessment {
    /// Returns the caller-declared exchange, market family, and query coverage.
    pub const fn scope(&self) -> MarketDiscoveryScope {
        self.scope
    }

    /// Returns traversal progress derived only from required partition executions.
    pub const fn traversal_status(&self) -> MarketDiscoveryPartitionPlanExecutionStatus {
        self.traversal_status
    }

    /// Returns the descriptive lifecycle-state coverage report.
    pub const fn lifecycle_coverage(&self) -> &MarketDiscoveryLifecycleCoverageAssessment {
        &self.lifecycle_coverage
    }

    /// Returns optional caller-supplied snapshot consistency provenance.
    pub fn consistency_evidence(&self) -> Option<&MarketDiscoverySnapshotConsistencyEvidence> {
        self.consistency_evidence.as_ref()
    }
}

impl MarketDiscoveryPartitionPlanExecution {
    /// Builds an independent snapshot assessment from caller-declared scope and evidence.
    ///
    /// The caller must ensure `scope` identifies the same exchange, market
    /// family, and query represented by this execution's partition plan. This
    /// method does not validate provider semantics or source references. It
    /// reports traversal status, lifecycle coverage diagnostics, and optional
    /// consistency provenance separately; none is promoted into a combined
    /// completeness decision.
    pub fn assess_snapshot(
        &self,
        scope: MarketDiscoveryScope,
        expected_lifecycle_states: &MarketDiscoveryLifecycleCoverage,
        consistency_evidence: Option<&MarketDiscoverySnapshotConsistencyEvidence>,
    ) -> MarketDiscoverySnapshotAssessment {
        MarketDiscoverySnapshotAssessment {
            scope,
            traversal_status: self.status(),
            lifecycle_coverage: self.assess_lifecycle_coverage(expected_lifecycle_states),
            consistency_evidence: consistency_evidence.cloned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MarketDiscoveryCoverage, MarketDiscoveryMarketFamily, MarketDiscoveryPartition,
        MarketDiscoveryPartitionPlan, MarketDiscoverySnapshotConsistencyBasis,
    };
    use candela_domain::{instrument::TradingStatus, market::Exchange};

    fn expected_states() -> MarketDiscoveryLifecycleCoverage {
        MarketDiscoveryLifecycleCoverage::new([TradingStatus::Trading]).unwrap()
    }

    fn scope(coverage: MarketDiscoveryCoverage) -> MarketDiscoveryScope {
        MarketDiscoveryScope::new(
            Exchange::Binance,
            MarketDiscoveryMarketFamily::Spot,
            coverage,
        )
    }

    fn execution(required: bool) -> MarketDiscoveryPartitionPlanExecution {
        let plan = MarketDiscoveryPartitionPlan::new([MarketDiscoveryPartition::new(
            "status:trading",
            required,
        )
        .unwrap()])
        .unwrap();
        MarketDiscoveryPartitionPlanExecution::new(&plan)
    }

    #[test]
    fn reports_traversal_scope_and_consistency_as_independent_dimensions() {
        let assessment = execution(true).assess_snapshot(
            scope(MarketDiscoveryCoverage::FullMarket),
            &expected_states(),
            None,
        );
        assert_eq!(
            assessment.traversal_status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
        assert_eq!(
            assessment.scope().coverage(),
            MarketDiscoveryCoverage::FullMarket
        );
        assert_eq!(
            assessment
                .lifecycle_coverage()
                .expected_states_not_declared(),
            &[TradingStatus::Trading]
        );
        assert!(assessment.consistency_evidence().is_none());
    }

    #[test]
    fn retains_filtered_scope_and_consistency_provenance_after_traversal_completion() {
        let mut execution = execution(true);
        execution.record_page("status:trading", None, None).unwrap();
        let consistency = MarketDiscoverySnapshotConsistencyEvidence::from_confirmation_policy(
            "policy:snapshot-confirmation:v1",
        )
        .unwrap();
        let assessment = execution.assess_snapshot(
            scope(MarketDiscoveryCoverage::Filtered),
            &expected_states(),
            Some(&consistency),
        );
        assert_eq!(
            assessment.traversal_status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Complete
        );
        assert_eq!(
            assessment.scope().coverage(),
            MarketDiscoveryCoverage::Filtered
        );
        assert_eq!(
            assessment.consistency_evidence().unwrap().basis(),
            MarketDiscoverySnapshotConsistencyBasis::ConservativeConfirmationPolicy
        );
    }

    #[test]
    fn preserves_no_required_partitions_without_claiming_completion() {
        let assessment = execution(false).assess_snapshot(
            scope(MarketDiscoveryCoverage::FullMarket),
            &expected_states(),
            None,
        );
        assert_eq!(
            assessment.traversal_status(),
            MarketDiscoveryPartitionPlanExecutionStatus::NoRequiredPartitions
        );
    }
}
