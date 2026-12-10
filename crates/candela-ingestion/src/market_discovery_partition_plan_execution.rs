//! Aggregate execution state for a declared market discovery partition plan.

use crate::{
    MarketDiscoveryPartitionExecution, MarketDiscoveryPartitionExecutionError,
    MarketDiscoveryPartitionExecutionStatus, MarketDiscoveryPartitionPlan,
    MarketDiscoveryPreparedPageRequest, MarketDiscoveryPreparedPageRequestError,
};

/// Aggregate traversal state derived from the required partitions in a plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarketDiscoveryPartitionPlanExecutionStatus {
    /// At least one required partition has not completed and none has failed.
    Pending,
    /// Every required partition completed successfully.
    Complete,
    /// At least one required partition failed.
    Failed,
    /// The plan contains no required partitions, so completion cannot be established.
    NoRequiredPartitions,
}

/// Runtime progress for every partition in an immutable discovery plan.
///
/// Partition executions retain declaration order. The aggregate status depends
/// only on required partitions: optional partitions neither block completion
/// nor turn a completed required traversal into a failure. A plan with no
/// required partitions has no completion criterion and reports
/// `NoRequiredPartitions` rather than vacuous completion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoveryPartitionPlanExecution {
    partitions: Vec<MarketDiscoveryPartitionExecution>,
    required_partition_count: usize,
}

impl MarketDiscoveryPartitionPlanExecution {
    /// Creates fresh pending executions for all partitions in the supplied plan.
    pub fn new(plan: &MarketDiscoveryPartitionPlan) -> Self {
        let partitions: Vec<_> = plan
            .partitions()
            .iter()
            .cloned()
            .map(MarketDiscoveryPartitionExecution::new)
            .collect();
        let required_partition_count = plan.required_partitions().count();

        Self {
            partitions,
            required_partition_count,
        }
    }

    /// Returns all partition executions in their original declaration order.
    pub fn partitions(&self) -> &[MarketDiscoveryPartitionExecution] {
        &self.partitions
    }

    /// Returns the execution for an exact partition identifier, if declared.
    pub fn partition(&self, partition_id: &str) -> Option<&MarketDiscoveryPartitionExecution> {
        self.partitions
            .iter()
            .find(|execution| execution.partition().id() == partition_id)
    }

    /// Returns the number of required partitions declared by the plan.
    pub const fn required_partition_count(&self) -> usize {
        self.required_partition_count
    }

    /// Returns the aggregate state derived from required partition executions.
    pub fn status(&self) -> MarketDiscoveryPartitionPlanExecutionStatus {
        if self.required_partition_count == 0 {
            return MarketDiscoveryPartitionPlanExecutionStatus::NoRequiredPartitions;
        }

        if self.partitions.iter().any(|execution| {
            execution.partition().is_required()
                && execution.status() == MarketDiscoveryPartitionExecutionStatus::Failed
        }) {
            return MarketDiscoveryPartitionPlanExecutionStatus::Failed;
        }

        if self
            .partitions
            .iter()
            .filter(|execution| execution.partition().is_required())
            .all(|execution| {
                execution.status() == MarketDiscoveryPartitionExecutionStatus::Complete
            })
        {
            return MarketDiscoveryPartitionPlanExecutionStatus::Complete;
        }

        MarketDiscoveryPartitionPlanExecutionStatus::Pending
    }

    /// Records a successfully fetched page for the identified partition.
    pub fn record_page(
        &mut self,
        partition_id: &str,
        requested_cursor: Option<&str>,
        next_cursor: Option<&str>,
    ) -> Result<(), MarketDiscoveryPartitionPlanExecutionError> {
        self.partition_execution_mut(partition_id)?
            .record_page(requested_cursor, next_cursor)?;
        Ok(())
    }

    /// Records a successfully validated page using its previously prepared request.
    ///
    /// The request's partition identifier selects the plan entry. The underlying
    /// execution verifies that the request belongs to that partition and that its
    /// cursor is still current. Descriptor compatibility remains the caller's
    /// responsibility. Call only after the adapter validates the response.
    pub fn record_prepared_page(
        &mut self,
        request: &MarketDiscoveryPreparedPageRequest,
        next_cursor: Option<&str>,
    ) -> Result<(), MarketDiscoveryPartitionPlanExecutionError> {
        self.partition_execution_mut(request.partition_id())?
            .record_prepared_page(request, next_cursor)?;
        Ok(())
    }

    /// Marks the identified partition execution as failed.
    pub fn mark_failed(
        &mut self,
        partition_id: &str,
    ) -> Result<(), MarketDiscoveryPartitionPlanExecutionError> {
        self.partition_execution_mut(partition_id)?.mark_failed()?;
        Ok(())
    }

    fn partition_execution_mut(
        &mut self,
        partition_id: &str,
    ) -> Result<&mut MarketDiscoveryPartitionExecution, MarketDiscoveryPartitionPlanExecutionError>
    {
        self.partitions
            .iter_mut()
            .find(|execution| execution.partition().id() == partition_id)
            .ok_or_else(|| {
                MarketDiscoveryPartitionPlanExecutionError::UnknownPartition(
                    partition_id.to_owned(),
                )
            })
    }
}

/// Invalid operation while updating aggregate partition-plan execution.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryPartitionPlanExecutionError {
    /// The identifier is not part of the declared partition plan.
    #[error("market discovery partition is not declared in the plan: {0}")]
    UnknownPartition(String),
    /// The identified partition rejected the requested state transition.
    #[error(transparent)]
    PartitionExecution(#[from] MarketDiscoveryPartitionExecutionError),
    /// The prepared page request did not match its partition execution.
    #[error(transparent)]
    PreparedPageRequest(#[from] MarketDiscoveryPreparedPageRequestError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MarketDiscoveryPartition;

    fn partition(id: &str, required: bool) -> MarketDiscoveryPartition {
        MarketDiscoveryPartition::new(id, required).unwrap()
    }

    fn plan() -> MarketDiscoveryPartitionPlan {
        MarketDiscoveryPartitionPlan::new([
            partition("required:trading", true),
            partition("optional:extended", false),
            partition("required:prelaunch", true),
        ])
        .unwrap()
    }

    fn execution() -> MarketDiscoveryPartitionPlanExecution {
        MarketDiscoveryPartitionPlanExecution::new(&plan())
    }

    #[test]
    fn starts_pending_and_preserves_partition_declaration_order() {
        let execution = execution();

        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
        assert_eq!(execution.required_partition_count(), 2);
        assert_eq!(
            execution
                .partitions()
                .iter()
                .map(|partition| partition.partition().id())
                .collect::<Vec<_>>(),
            [
                "required:trading",
                "optional:extended",
                "required:prelaunch"
            ]
        );
    }

    #[test]
    fn completes_only_after_every_required_partition_terminates() {
        let mut execution = execution();

        execution
            .record_page("required:trading", None, None)
            .unwrap();
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );

        execution
            .record_page("required:prelaunch", None, Some("next"))
            .unwrap();
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );

        execution
            .record_page("required:prelaunch", Some("next"), None)
            .unwrap();
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Complete
        );
    }

    #[test]
    fn optional_partition_does_not_gate_required_completion() {
        let mut execution = execution();
        execution.mark_failed("optional:extended").unwrap();
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
        execution
            .record_page("required:trading", None, None)
            .unwrap();
        execution
            .record_page("required:prelaunch", None, None)
            .unwrap();

        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Complete
        );
        assert_eq!(
            execution.partition("optional:extended").unwrap().status(),
            MarketDiscoveryPartitionExecutionStatus::Failed
        );
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Complete
        );
    }

    #[test]
    fn required_failure_fails_aggregate_execution() {
        let mut execution = execution();
        execution.mark_failed("required:prelaunch").unwrap();

        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Failed
        );
        assert_eq!(
            execution.partition("required:prelaunch").unwrap().status(),
            MarketDiscoveryPartitionExecutionStatus::Failed
        );
    }

    #[test]
    fn rejects_undeclared_partition_without_changing_state() {
        let mut execution = execution();

        assert_eq!(
            execution.record_page("unknown", None, None),
            Err(MarketDiscoveryPartitionPlanExecutionError::UnknownPartition("unknown".to_owned()))
        );
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
    }

    #[test]
    fn records_prepared_page_on_the_partition_selected_by_its_request() {
        use crate::{
            MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope,
            MarketDiscoveryMarketFamily, MarketDiscoveryQueryDescriptor,
            MarketDiscoveryQueryParameter, MarketDiscoveryScope,
        };
        use candela_domain::market::Exchange;

        let mut execution = execution();
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::LinearDerivatives,
            MarketDiscoveryCoverage::FullMarket,
        );
        let effective = MarketDiscoveryEffectiveQueryScope::new(
            scope,
            [MarketDiscoveryQueryParameter::new("category", "linear").unwrap()],
        )
        .unwrap();
        let descriptor =
            MarketDiscoveryQueryDescriptor::new("bybit:v5:instruments", effective).unwrap();
        let request = execution
            .partition("required:trading")
            .unwrap()
            .prepare_page_request(descriptor)
            .unwrap();

        execution.record_prepared_page(&request, None).unwrap();
        assert_eq!(
            execution.partition("required:trading").unwrap().status(),
            MarketDiscoveryPartitionExecutionStatus::Complete
        );
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
    }

    #[test]
    fn rejects_prepared_request_from_an_independent_plan_execution() {
        use crate::{
            MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope,
            MarketDiscoveryMarketFamily, MarketDiscoveryQueryDescriptor,
            MarketDiscoveryQueryParameter, MarketDiscoveryScope,
        };
        use candela_domain::market::Exchange;

        let original = execution();
        let mut independent = execution();
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::LinearDerivatives,
            MarketDiscoveryCoverage::FullMarket,
        );
        let effective = MarketDiscoveryEffectiveQueryScope::new(
            scope,
            [MarketDiscoveryQueryParameter::new("category", "linear").unwrap()],
        )
        .unwrap();
        let descriptor =
            MarketDiscoveryQueryDescriptor::new("bybit:v5:instruments", effective).unwrap();
        let request = original
            .partition("required:trading")
            .unwrap()
            .prepare_page_request(descriptor)
            .unwrap();

        assert_eq!(
            independent.record_prepared_page(&request, None),
            Err(
                MarketDiscoveryPartitionPlanExecutionError::PreparedPageRequest(
                    MarketDiscoveryPreparedPageRequestError::ExecutionMismatch
                )
            )
        );
        assert_eq!(
            independent
                .partition("required:trading")
                .unwrap()
                .expected_cursor(),
            None
        );
        assert_eq!(
            independent.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
    }

    #[test]
    fn no_required_partitions_never_claims_completion() {
        let plan = MarketDiscoveryPartitionPlan::new([
            partition("optional:one", false),
            partition("optional:two", false),
        ])
        .unwrap();
        let mut execution = MarketDiscoveryPartitionPlanExecution::new(&plan);

        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::NoRequiredPartitions
        );
        execution.record_page("optional:one", None, None).unwrap();
        execution.record_page("optional:two", None, None).unwrap();
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::NoRequiredPartitions
        );
    }

    #[test]
    fn propagates_partition_cursor_validation_errors() {
        let mut execution = execution();

        assert_eq!(
            execution.record_page("required:trading", Some("wrong"), None),
            Err(
                MarketDiscoveryPartitionPlanExecutionError::PartitionExecution(
                    MarketDiscoveryPartitionExecutionError::UnexpectedRequestCursor {
                        expected: None,
                        actual: Some("wrong".to_owned()),
                    }
                )
            )
        );
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionPlanExecutionStatus::Pending
        );
    }
}
