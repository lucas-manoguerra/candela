use candela_domain::{instrument::TradingStatus, market::Exchange};
use candela_ingestion::{
    MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope, MarketDiscoveryLifecycleCoverage,
    MarketDiscoveryLifecycleCoverageEvidence, MarketDiscoveryLifecycleCoverageEvidenceBasis,
    MarketDiscoveryMarketFamily, MarketDiscoveryPartition, MarketDiscoveryPartitionExecution,
    MarketDiscoveryPartitionExecutionError, MarketDiscoveryPartitionExecutionStatus,
    MarketDiscoveryPartitionPlan, MarketDiscoveryPartitionPlanExecutionError,
    MarketDiscoveryPartitionPlanExecutionStatus, MarketDiscoveryPreparedPageRequestError,
    MarketDiscoveryQueryDescriptor, MarketDiscoveryQueryParameter, MarketDiscoveryScope,
    MarketDiscoverySnapshotConsistencyBasis, MarketDiscoverySnapshotConsistencyEvidence,
    MarketDiscoverySnapshotCoordinator, MarketDiscoverySnapshotCoordinatorError,
};
fn descriptor() -> MarketDiscoveryQueryDescriptor {
    let scope = MarketDiscoveryScope::new(
        Exchange::Bybit,
        MarketDiscoveryMarketFamily::LinearDerivatives,
        MarketDiscoveryCoverage::FullMarket,
    );
    let effective_scope = MarketDiscoveryEffectiveQueryScope::new(
        scope,
        [MarketDiscoveryQueryParameter::new("category", "linear").unwrap()],
    )
    .unwrap();
    MarketDiscoveryQueryDescriptor::new("bybit:v5:instruments", effective_scope).unwrap()
}

fn other_descriptor() -> MarketDiscoveryQueryDescriptor {
    let scope = MarketDiscoveryScope::new(
        Exchange::Bybit,
        MarketDiscoveryMarketFamily::LinearDerivatives,
        MarketDiscoveryCoverage::Filtered,
    );
    let effective_scope = MarketDiscoveryEffectiveQueryScope::new(
        scope,
        [
            MarketDiscoveryQueryParameter::new("category", "linear").unwrap(),
            MarketDiscoveryQueryParameter::new("baseCoin", "BTC").unwrap(),
        ],
    )
    .unwrap();
    MarketDiscoveryQueryDescriptor::new("bybit:v5:instruments", effective_scope).unwrap()
}

fn expected_states() -> MarketDiscoveryLifecycleCoverage {
    MarketDiscoveryLifecycleCoverage::new([TradingStatus::PreLaunch, TradingStatus::Trading])
        .unwrap()
}

fn coordinator() -> MarketDiscoverySnapshotCoordinator {
    let plan = MarketDiscoveryPartitionPlan::new([
        MarketDiscoveryPartition::new("status:Trading", true)
            .unwrap()
            .with_lifecycle_coverage_evidence(
                MarketDiscoveryLifecycleCoverageEvidence::new(
                    MarketDiscoveryLifecycleCoverage::new([TradingStatus::Trading]).unwrap(),
                    MarketDiscoveryLifecycleCoverageEvidenceBasis::ObservedResponse,
                    "fixture:bybit:trading",
                )
                .unwrap(),
            ),
        MarketDiscoveryPartition::new("status:PreLaunch", true)
            .unwrap()
            .with_lifecycle_coverage(
                MarketDiscoveryLifecycleCoverage::new([TradingStatus::PreLaunch]).unwrap(),
            ),
        MarketDiscoveryPartition::new("provider:extended", false).unwrap(),
    ])
    .unwrap();
    MarketDiscoverySnapshotCoordinator::new(
        descriptor(),
        &plan,
        expected_states(),
        Some(
            MarketDiscoverySnapshotConsistencyEvidence::from_confirmation_policy(
                "policy:bybit:snapshot-confirmation:v1",
            )
            .unwrap(),
        ),
    )
}

#[test]
fn prepares_pages_with_the_bound_descriptor_and_advances_cursor() {
    let mut coordinator = coordinator();

    let first = coordinator.prepare_page_request("status:Trading").unwrap();
    assert_eq!(first.descriptor(), coordinator.descriptor());
    assert_eq!(first.partition_id(), "status:Trading");
    assert_eq!(first.requested_cursor(), None);

    coordinator
        .record_prepared_page(&first, Some("cursor/one"))
        .unwrap();
    let second = coordinator.prepare_page_request("status:Trading").unwrap();
    assert_eq!(second.descriptor(), coordinator.descriptor());
    assert_eq!(second.requested_cursor(), Some("cursor/one"));

    coordinator.record_prepared_page(&second, None).unwrap();
    assert_eq!(
        coordinator.partition("status:Trading").unwrap().status(),
        MarketDiscoveryPartitionExecutionStatus::Complete
    );
}

#[test]
fn rejects_a_mismatched_descriptor_without_mutating_execution() {
    let mut coordinator = coordinator();
    let independent = MarketDiscoveryPartitionExecution::new(
        MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
    );
    let request = independent
        .prepare_page_request(other_descriptor())
        .unwrap();

    assert_eq!(
        coordinator.record_prepared_page(&request, Some("cursor")),
        Err(MarketDiscoverySnapshotCoordinatorError::DescriptorMismatch)
    );
    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Pending
    );
    assert_eq!(
        coordinator
            .partition("status:Trading")
            .unwrap()
            .expected_cursor(),
        None
    );
}

#[test]
fn rejects_an_independent_matching_descriptor_execution() {
    let mut coordinator = coordinator();
    let independent = MarketDiscoveryPartitionExecution::new(
        MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
    );
    let request = independent
        .prepare_page_request(coordinator.descriptor().clone())
        .unwrap();

    assert_eq!(
        coordinator.record_prepared_page(&request, Some("cursor")),
        Err(
            MarketDiscoverySnapshotCoordinatorError::PartitionPlanExecution(
                MarketDiscoveryPartitionPlanExecutionError::PreparedPageRequest(
                    MarketDiscoveryPreparedPageRequestError::ExecutionMismatch
                )
            )
        )
    );
    assert_eq!(
        coordinator
            .partition("status:Trading")
            .unwrap()
            .expected_cursor(),
        None
    );
}

#[test]
fn rejects_unknown_partitions_without_mutating_execution() {
    let mut coordinator = coordinator();

    assert_eq!(
        coordinator.prepare_page_request("unknown"),
        Err(MarketDiscoverySnapshotCoordinatorError::UnknownPartition(
            "unknown".to_owned()
        ))
    );
    assert_eq!(
        coordinator.mark_failed("unknown"),
        Err(MarketDiscoverySnapshotCoordinatorError::UnknownPartition(
            "unknown".to_owned()
        ))
    );
    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Pending
    );
}

#[test]
fn rejects_stale_prepared_cursors_without_advancing_twice() {
    let mut coordinator = coordinator();
    let request = coordinator.prepare_page_request("status:Trading").unwrap();
    coordinator
        .record_prepared_page(&request, Some("cursor/one"))
        .unwrap();

    assert!(matches!(
        coordinator.record_prepared_page(&request, None),
        Err(
            MarketDiscoverySnapshotCoordinatorError::PartitionPlanExecution(
                MarketDiscoveryPartitionPlanExecutionError::PreparedPageRequest(
                    MarketDiscoveryPreparedPageRequestError::PartitionExecution(
                        MarketDiscoveryPartitionExecutionError::UnexpectedRequestCursor { .. }
                    )
                )
            )
        )
    ));
    assert_eq!(
        coordinator
            .partition("status:Trading")
            .unwrap()
            .expected_cursor(),
        Some("cursor/one")
    );
}

#[test]
fn rejects_requests_for_undeclared_partitions() {
    let mut coordinator = coordinator();
    let independent = MarketDiscoveryPartitionExecution::new(
        MarketDiscoveryPartition::new("undeclared", true).unwrap(),
    );
    let request = independent
        .prepare_page_request(coordinator.descriptor().clone())
        .unwrap();

    assert_eq!(
        coordinator.record_prepared_page(&request, None),
        Err(MarketDiscoverySnapshotCoordinatorError::UnknownPartition(
            "undeclared".to_owned()
        ))
    );
    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Pending
    );
}

#[test]
fn terminal_partitions_reject_new_page_preparation() {
    let mut coordinator = coordinator();
    coordinator.mark_failed("status:Trading").unwrap();

    assert_eq!(
        coordinator.prepare_page_request("status:Trading"),
        Err(
            MarketDiscoverySnapshotCoordinatorError::PreparedPageRequest(
                MarketDiscoveryPreparedPageRequestError::PartitionNotPending(
                    MarketDiscoveryPartitionExecutionStatus::Failed
                )
            )
        )
    );
    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Failed
    );
}
#[test]
fn optional_failure_does_not_block_required_partition_completion() {
    let mut coordinator = coordinator();
    coordinator.mark_failed("provider:extended").unwrap();
    coordinator
        .record_prepared_page(
            &coordinator.prepare_page_request("status:Trading").unwrap(),
            None,
        )
        .unwrap();
    coordinator
        .record_prepared_page(
            &coordinator
                .prepare_page_request("status:PreLaunch")
                .unwrap(),
            None,
        )
        .unwrap();

    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Complete
    );
    assert_eq!(
        coordinator.partition("provider:extended").unwrap().status(),
        MarketDiscoveryPartitionExecutionStatus::Failed
    );
}

#[test]
fn assessment_derives_scope_lifecycle_and_consistency_from_coordinator() {
    let coordinator = coordinator();
    let assessment = coordinator.assess_snapshot();

    assert_eq!(assessment.scope(), descriptor().effective_scope().scope());
    assert_eq!(
        assessment.traversal_status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Pending
    );
    assert!(
        assessment
            .lifecycle_coverage()
            .declared_states()
            .contains(&TradingStatus::Trading)
    );
    assert!(
        assessment
            .lifecycle_coverage()
            .declared_states()
            .contains(&TradingStatus::PreLaunch)
    );
    assert_eq!(
        assessment.consistency_evidence().unwrap().basis(),
        MarketDiscoverySnapshotConsistencyBasis::ConservativeConfirmationPolicy
    );
}

#[test]
fn no_required_partitions_never_claim_completion() {
    let plan = MarketDiscoveryPartitionPlan::new([MarketDiscoveryPartition::new(
        "provider:optional",
        false,
    )
    .unwrap()])
    .unwrap();
    let coordinator =
        MarketDiscoverySnapshotCoordinator::new(descriptor(), &plan, expected_states(), None);

    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::NoRequiredPartitions
    );
    assert_eq!(
        coordinator.assess_snapshot().traversal_status(),
        MarketDiscoveryPartitionPlanExecutionStatus::NoRequiredPartitions
    );
}
