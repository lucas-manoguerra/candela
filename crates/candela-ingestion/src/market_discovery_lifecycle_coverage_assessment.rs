//! Descriptive lifecycle coverage assessment across required discovery partitions.

use candela_domain::instrument::TradingStatus;

use crate::{MarketDiscoveryLifecycleCoverage, MarketDiscoveryPartitionPlanExecution};

/// Descriptive union and gap report for lifecycle coverage in required partitions.
///
/// This assessment compares caller-supplied expected states with declarations
/// and attached provenance records. It does not verify referenced sources,
/// establish that a partition is exhaustive, prove full-market coverage, or
/// imply traversal completion or snapshot consistency.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoveryLifecycleCoverageAssessment {
    declared_states: Vec<TradingStatus>,
    evidence_recorded_states: Vec<TradingStatus>,
    expected_states_not_declared: Vec<TradingStatus>,
    expected_states_without_evidence: Vec<TradingStatus>,
    required_partitions_without_coverage: Vec<String>,
    required_partitions_without_evidence: Vec<String>,
}

impl MarketDiscoveryLifecycleCoverageAssessment {
    /// Returns the union of states declared by required partitions, in stable plan order.
    pub fn declared_states(&self) -> &[TradingStatus] {
        &self.declared_states
    }

    /// Returns the union of states recorded by attached evidence records.
    ///
    /// Evidence records remain caller-provided claims or observations; this
    /// union is not an independently verified provider guarantee.
    pub fn evidence_recorded_states(&self) -> &[TradingStatus] {
        &self.evidence_recorded_states
    }

    /// Returns expected states absent from every required partition declaration.
    pub fn expected_states_not_declared(&self) -> &[TradingStatus] {
        &self.expected_states_not_declared
    }

    /// Returns expected states absent from every required partition evidence record.
    pub fn expected_states_without_evidence(&self) -> &[TradingStatus] {
        &self.expected_states_without_evidence
    }

    /// Returns required partition identifiers with no lifecycle coverage declaration.
    pub fn required_partitions_without_coverage(&self) -> &[String] {
        &self.required_partitions_without_coverage
    }

    /// Returns required partition identifiers without attached coverage provenance.
    pub fn required_partitions_without_evidence(&self) -> &[String] {
        &self.required_partitions_without_evidence
    }
}

impl MarketDiscoveryPartitionPlanExecution {
    /// Compares required-partition declarations and evidence with an explicit expected state set.
    ///
    /// Optional partitions are excluded. The returned report is descriptive
    /// only: even when no expected state is missing, this method does not
    /// establish exhaustive lifecycle coverage or a complete market snapshot.
    pub fn assess_lifecycle_coverage(
        &self,
        expected: &MarketDiscoveryLifecycleCoverage,
    ) -> MarketDiscoveryLifecycleCoverageAssessment {
        let mut declared_states = Vec::new();
        let mut evidence_recorded_states = Vec::new();
        let mut required_partitions_without_coverage = Vec::new();
        let mut required_partitions_without_evidence = Vec::new();

        for execution in self.partitions() {
            let partition = execution.partition();
            if !partition.is_required() {
                continue;
            }

            match partition.lifecycle_coverage() {
                Some(coverage) => extend_unique(&mut declared_states, coverage.states()),
                None => required_partitions_without_coverage.push(partition.id().to_owned()),
            }

            match partition.lifecycle_coverage_evidence() {
                Some(evidence) => {
                    extend_unique(&mut evidence_recorded_states, evidence.coverage().states());
                }
                None => required_partitions_without_evidence.push(partition.id().to_owned()),
            }
        }

        let expected_states_not_declared = expected
            .states()
            .iter()
            .copied()
            .filter(|state| !declared_states.contains(state))
            .collect();
        let expected_states_without_evidence = expected
            .states()
            .iter()
            .copied()
            .filter(|state| !evidence_recorded_states.contains(state))
            .collect();

        MarketDiscoveryLifecycleCoverageAssessment {
            declared_states,
            evidence_recorded_states,
            expected_states_not_declared,
            expected_states_without_evidence,
            required_partitions_without_coverage,
            required_partitions_without_evidence,
        }
    }
}

fn extend_unique(target: &mut Vec<TradingStatus>, states: &[TradingStatus]) {
    for state in states {
        if !target.contains(state) {
            target.push(*state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MarketDiscoveryLifecycleCoverageEvidence, MarketDiscoveryLifecycleCoverageEvidenceBasis,
        MarketDiscoveryPartition, MarketDiscoveryPartitionPlan,
    };

    fn coverage(states: &[TradingStatus]) -> MarketDiscoveryLifecycleCoverage {
        MarketDiscoveryLifecycleCoverage::new(states.iter().copied()).unwrap()
    }

    fn evidence(
        states: &[TradingStatus],
        source: &str,
    ) -> MarketDiscoveryLifecycleCoverageEvidence {
        MarketDiscoveryLifecycleCoverageEvidence::new(
            coverage(states),
            MarketDiscoveryLifecycleCoverageEvidenceBasis::ObservedResponse,
            source,
        )
        .unwrap()
    }

    fn execution() -> MarketDiscoveryPartitionPlanExecution {
        let plan = MarketDiscoveryPartitionPlan::new([
            MarketDiscoveryPartition::new("required:trading", true)
                .unwrap()
                .with_lifecycle_coverage_evidence(evidence(
                    &[TradingStatus::Trading, TradingStatus::Suspended],
                    "capture:trading",
                )),
            MarketDiscoveryPartition::new("required:prelaunch", true)
                .unwrap()
                .with_lifecycle_coverage(coverage(&[TradingStatus::PreLaunch])),
            MarketDiscoveryPartition::new("optional:delisted", false)
                .unwrap()
                .with_lifecycle_coverage_evidence(evidence(
                    &[TradingStatus::Delisted],
                    "capture:delisted",
                )),
        ])
        .unwrap();
        MarketDiscoveryPartitionPlanExecution::new(&plan)
    }

    #[test]
    fn reports_required_partition_unions_and_expected_state_gaps() {
        let assessment = execution().assess_lifecycle_coverage(&coverage(&[
            TradingStatus::PreLaunch,
            TradingStatus::Trading,
            TradingStatus::Suspended,
            TradingStatus::Delisted,
        ]));

        assert_eq!(
            assessment.declared_states(),
            &[
                TradingStatus::Trading,
                TradingStatus::Suspended,
                TradingStatus::PreLaunch,
            ]
        );
        assert_eq!(
            assessment.evidence_recorded_states(),
            &[TradingStatus::Trading, TradingStatus::Suspended]
        );
        assert_eq!(
            assessment.expected_states_not_declared(),
            &[TradingStatus::Delisted]
        );
        assert_eq!(
            assessment.expected_states_without_evidence(),
            &[TradingStatus::PreLaunch, TradingStatus::Delisted]
        );
        assert!(assessment.required_partitions_without_coverage().is_empty());
        assert_eq!(
            assessment.required_partitions_without_evidence(),
            &["required:prelaunch".to_owned()]
        );
    }

    #[test]
    fn reports_required_partitions_missing_both_declaration_and_evidence() {
        let plan = MarketDiscoveryPartitionPlan::new([MarketDiscoveryPartition::new(
            "required:unclassified",
            true,
        )
        .unwrap()])
        .unwrap();
        let assessment = MarketDiscoveryPartitionPlanExecution::new(&plan)
            .assess_lifecycle_coverage(&coverage(&[TradingStatus::Trading]));

        assert_eq!(
            assessment.required_partitions_without_coverage(),
            &["required:unclassified".to_owned()]
        );
        assert_eq!(
            assessment.required_partitions_without_evidence(),
            &["required:unclassified".to_owned()]
        );
        assert_eq!(
            assessment.expected_states_not_declared(),
            &[TradingStatus::Trading]
        );
        assert_eq!(
            assessment.expected_states_without_evidence(),
            &[TradingStatus::Trading]
        );
    }

    #[test]
    fn deduplicates_states_across_required_partitions_in_plan_order() {
        let plan = MarketDiscoveryPartitionPlan::new([
            MarketDiscoveryPartition::new("required:first", true)
                .unwrap()
                .with_lifecycle_coverage(coverage(&[
                    TradingStatus::Trading,
                    TradingStatus::PreLaunch,
                ])),
            MarketDiscoveryPartition::new("required:second", true)
                .unwrap()
                .with_lifecycle_coverage(coverage(&[
                    TradingStatus::PreLaunch,
                    TradingStatus::Suspended,
                ])),
        ])
        .unwrap();
        let assessment = MarketDiscoveryPartitionPlanExecution::new(&plan)
            .assess_lifecycle_coverage(&coverage(&[TradingStatus::Trading]));

        assert_eq!(
            assessment.declared_states(),
            &[
                TradingStatus::Trading,
                TradingStatus::PreLaunch,
                TradingStatus::Suspended,
            ]
        );
        assert!(
            assessment
                .expected_states_without_evidence()
                .contains(&TradingStatus::Trading)
        );
    }
}
