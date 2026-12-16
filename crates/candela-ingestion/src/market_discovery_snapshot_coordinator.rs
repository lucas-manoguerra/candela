//! Provider-neutral coordination for one prepared market-discovery snapshot.

use crate::{
    MarketDiscoveryLifecycleCoverage, MarketDiscoveryPartitionPlan,
    MarketDiscoveryPartitionPlanExecution, MarketDiscoveryPartitionPlanExecutionError,
    MarketDiscoveryPartitionPlanExecutionStatus, MarketDiscoveryPreparedPageRequest,
    MarketDiscoveryPreparedPageRequestError, MarketDiscoveryQueryDescriptor,
    MarketDiscoverySnapshotAssessment, MarketDiscoverySnapshotConsistencyEvidence,
};

/// Synchronous state coordinator for one declared market-discovery operation.
///
/// The coordinator binds a single query descriptor to one partition-plan
/// execution. It prepares page requests with that descriptor and rejects
/// responses prepared for a different operation before delegating cursor and
/// execution-identity validation to the underlying partition state machine.
///
/// It performs no provider I/O, response parsing, concurrency, catalog mutation,
/// or absence reconciliation. Callers may record a page only after the provider
/// adapter has successfully received and validated its response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoverySnapshotCoordinator {
    descriptor: MarketDiscoveryQueryDescriptor,
    execution: MarketDiscoveryPartitionPlanExecution,
    expected_lifecycle_states: MarketDiscoveryLifecycleCoverage,
    consistency_evidence: Option<MarketDiscoverySnapshotConsistencyEvidence>,
}

impl MarketDiscoverySnapshotCoordinator {
    /// Creates a coordinator bound to one query descriptor and partition plan.
    pub fn new(
        descriptor: MarketDiscoveryQueryDescriptor,
        plan: &MarketDiscoveryPartitionPlan,
        expected_lifecycle_states: MarketDiscoveryLifecycleCoverage,
        consistency_evidence: Option<MarketDiscoverySnapshotConsistencyEvidence>,
    ) -> Self {
        Self {
            descriptor,
            execution: MarketDiscoveryPartitionPlanExecution::new(plan),
            expected_lifecycle_states,
            consistency_evidence,
        }
    }

    /// Returns the immutable provider operation and effective query scope.
    pub fn descriptor(&self) -> &MarketDiscoveryQueryDescriptor {
        &self.descriptor
    }

    /// Returns partition executions in their original declaration order.
    pub fn partitions(&self) -> &[crate::MarketDiscoveryPartitionExecution] {
        self.execution.partitions()
    }

    /// Returns the execution for an exact declared partition identifier.
    pub fn partition(
        &self,
        partition_id: &str,
    ) -> Option<&crate::MarketDiscoveryPartitionExecution> {
        self.execution.partition(partition_id)
    }

    /// Returns aggregate traversal status derived from required partitions.
    pub fn status(&self) -> MarketDiscoveryPartitionPlanExecutionStatus {
        self.execution.status()
    }

    /// Prepares a page request for a declared partition using the bound descriptor.
    ///
    /// Preparing a request does not reserve or mutate the partition. If another
    /// page is recorded before this request is used, the underlying cursor check
    /// rejects the stale request.
    pub fn prepare_page_request(
        &self,
        partition_id: &str,
    ) -> Result<MarketDiscoveryPreparedPageRequest, MarketDiscoverySnapshotCoordinatorError> {
        let partition = self.execution.partition(partition_id).ok_or_else(|| {
            MarketDiscoverySnapshotCoordinatorError::UnknownPartition(partition_id.to_owned())
        })?;

        Ok(partition.prepare_page_request(self.descriptor.clone())?)
    }

    /// Records a previously prepared page after the provider response is validated.
    ///
    /// The descriptor must exactly match this coordinator's operation. The
    /// underlying execution then verifies partition identity, execution identity,
    /// and the exact cursor expected for the page.
    pub fn record_prepared_page(
        &mut self,
        request: &MarketDiscoveryPreparedPageRequest,
        next_cursor: Option<&str>,
    ) -> Result<(), MarketDiscoverySnapshotCoordinatorError> {
        if request.descriptor() != &self.descriptor {
            return Err(MarketDiscoverySnapshotCoordinatorError::DescriptorMismatch);
        }
        if self.execution.partition(request.partition_id()).is_none() {
            return Err(MarketDiscoverySnapshotCoordinatorError::UnknownPartition(
                request.partition_id().to_owned(),
            ));
        }

        self.execution.record_prepared_page(request, next_cursor)?;
        Ok(())
    }

    /// Marks a declared partition as failed.
    pub fn mark_failed(
        &mut self,
        partition_id: &str,
    ) -> Result<(), MarketDiscoverySnapshotCoordinatorError> {
        if self.execution.partition(partition_id).is_none() {
            return Err(MarketDiscoverySnapshotCoordinatorError::UnknownPartition(
                partition_id.to_owned(),
            ));
        }

        self.execution.mark_failed(partition_id)?;
        Ok(())
    }

    /// Builds the independent traversal, lifecycle-coverage, and consistency assessment.
    ///
    /// This report intentionally does not produce a combined completeness or
    /// reconciliation-readiness decision.
    pub fn assess_snapshot(&self) -> MarketDiscoverySnapshotAssessment {
        self.execution.assess_snapshot(
            self.descriptor.effective_scope().scope(),
            &self.expected_lifecycle_states,
            self.consistency_evidence.as_ref(),
        )
    }
}

/// Invalid operation involving a market-discovery snapshot coordinator.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoverySnapshotCoordinatorError {
    /// The requested partition is not declared in the coordinator's plan.
    #[error("market discovery partition is not declared in the snapshot plan: {0}")]
    UnknownPartition(String),
    /// The prepared page request belongs to a different provider operation or query scope.
    #[error("prepared market discovery page descriptor does not match the snapshot coordinator")]
    DescriptorMismatch,
    /// The prepared page request or partition-plan transition was rejected.
    #[error(transparent)]
    PreparedPageRequest(#[from] MarketDiscoveryPreparedPageRequestError),
    /// The partition-plan execution rejected the requested state transition.
    #[error(transparent)]
    PartitionPlanExecution(#[from] MarketDiscoveryPartitionPlanExecutionError),
}
