//! Typed preparation of one market discovery page query.

use std::sync::Arc;

use crate::{
    MarketDiscoveryPartitionExecution, MarketDiscoveryPartitionExecutionError,
    MarketDiscoveryPartitionExecutionStatus, MarketDiscoveryQueryDescriptor,
};

/// A page query prepared from a pending partition execution.
///
/// This value binds the provider operation and declared scope to the exact
/// partition and cursor expected by the current traversal state. It is an
/// immutable preparation snapshot only: it does not reserve the partition,
/// prove that a request was built or sent, or record a provider response. Its
/// private execution identity prevents it from advancing an independent or
/// cloned partition execution; cloning the request retains that identity.
/// Callers remain responsible for ensuring the descriptor is compatible with
/// the selected partition and for reporting the response through
/// `MarketDiscoveryPartitionExecution::record_prepared_page`.
#[derive(Clone, Debug)]
pub struct MarketDiscoveryPreparedPageRequest {
    descriptor: MarketDiscoveryQueryDescriptor,
    partition_id: String,
    requested_cursor: Option<String>,
    execution_identity: Arc<()>,
}

impl PartialEq for MarketDiscoveryPreparedPageRequest {
    fn eq(&self, other: &Self) -> bool {
        self.descriptor == other.descriptor
            && self.partition_id == other.partition_id
            && self.requested_cursor == other.requested_cursor
    }
}

impl Eq for MarketDiscoveryPreparedPageRequest {}

impl MarketDiscoveryPreparedPageRequest {
    /// Returns the provider operation and declared effective query scope.
    pub fn descriptor(&self) -> &MarketDiscoveryQueryDescriptor {
        &self.descriptor
    }

    /// Returns the exact partition identifier selected for this page.
    pub fn partition_id(&self) -> &str {
        &self.partition_id
    }

    /// Returns the exact cursor expected for this page, if this is not the first page.
    pub fn requested_cursor(&self) -> Option<&str> {
        self.requested_cursor.as_deref()
    }
}

impl MarketDiscoveryPartitionExecution {
    /// Prepares a page query using this pending execution's exact expected cursor.
    ///
    /// The returned value does not mutate or reserve this execution. If the
    /// execution changes before the request is sent, the caller must prepare a
    /// fresh value from the updated execution state.
    pub fn prepare_page_request(
        &self,
        descriptor: MarketDiscoveryQueryDescriptor,
    ) -> Result<MarketDiscoveryPreparedPageRequest, MarketDiscoveryPreparedPageRequestError> {
        if self.status() != MarketDiscoveryPartitionExecutionStatus::Pending {
            return Err(
                MarketDiscoveryPreparedPageRequestError::PartitionNotPending(self.status()),
            );
        }

        Ok(MarketDiscoveryPreparedPageRequest {
            descriptor,
            partition_id: self.partition().id().to_owned(),
            requested_cursor: self.expected_cursor().map(str::to_owned),
            execution_identity: Arc::clone(&self.identity),
        })
    }

    /// Records a successfully validated page against its partition and prepared cursor.
    ///
    /// Call this only after the provider response has been received and validated by
    /// the adapter. The request must identify this partition and still match its
    /// currently expected cursor. Descriptor compatibility remains the caller's
    /// responsibility. This method performs no I/O or payload validation.
    pub fn record_prepared_page(
        &mut self,
        request: &MarketDiscoveryPreparedPageRequest,
        next_cursor: Option<&str>,
    ) -> Result<(), MarketDiscoveryPreparedPageRequestError> {
        if request.partition_id() != self.partition().id() {
            return Err(MarketDiscoveryPreparedPageRequestError::PartitionMismatch {
                expected: self.partition().id().to_owned(),
                actual: request.partition_id().to_owned(),
            });
        }

        if !Arc::ptr_eq(&request.execution_identity, &self.identity) {
            return Err(MarketDiscoveryPreparedPageRequestError::ExecutionMismatch);
        }

        self.record_page(request.requested_cursor(), next_cursor)?;
        Ok(())
    }
}

/// Invalid operation involving a prepared page request.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryPreparedPageRequestError {
    /// The partition execution has already completed or failed.
    #[error("cannot prepare a market discovery page request for a terminal partition: {0:?}")]
    PartitionNotPending(MarketDiscoveryPartitionExecutionStatus),
    /// The prepared request was created by a different execution instance.
    #[error("prepared market discovery request belongs to another execution instance")]
    ExecutionMismatch,
    /// The prepared request identifies a different partition.
    #[error("prepared market discovery request belongs to partition {actual}, not {expected}")]
    PartitionMismatch {
        /// Partition identifier owned by this execution.
        expected: String,
        /// Partition identifier embedded in the prepared request.
        actual: String,
    },
    /// The prepared request could not advance this partition's cursor chain.
    #[error(transparent)]
    PartitionExecution(#[from] MarketDiscoveryPartitionExecutionError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope, MarketDiscoveryMarketFamily,
        MarketDiscoveryPartition, MarketDiscoveryQueryParameter, MarketDiscoveryScope,
    };
    use candela_domain::market::Exchange;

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

    fn execution() -> MarketDiscoveryPartitionExecution {
        MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
        )
    }

    #[test]
    fn prepares_first_page_without_a_cursor() {
        let execution = execution();
        let request = execution.prepare_page_request(descriptor()).unwrap();

        assert_eq!(request.partition_id(), "status:Trading");
        assert_eq!(request.requested_cursor(), None);
        assert_eq!(request.descriptor().operation_id(), "bybit:v5:instruments");
        assert_eq!(execution.expected_cursor(), None);
    }

    #[test]
    fn prepares_follow_up_page_with_the_exact_expected_cursor() {
        let mut execution = execution();
        execution.record_page(None, Some(" cursor/a ")).unwrap();

        let request = execution.prepare_page_request(descriptor()).unwrap();

        assert_eq!(request.partition_id(), "status:Trading");
        assert_eq!(request.requested_cursor(), Some(" cursor/a "));
        assert_eq!(execution.expected_cursor(), Some(" cursor/a "));
    }

    #[test]
    fn records_a_page_only_for_its_prepared_partition_and_expected_cursor() {
        let mut execution = execution();
        let request = execution.prepare_page_request(descriptor()).unwrap();

        execution
            .record_prepared_page(&request, Some("cursor-a"))
            .unwrap();
        assert_eq!(execution.expected_cursor(), Some("cursor-a"));

        assert!(matches!(
            execution.record_prepared_page(&request, None),
            Err(MarketDiscoveryPreparedPageRequestError::PartitionExecution(
                MarketDiscoveryPartitionExecutionError::UnexpectedRequestCursor { .. }
            ))
        ));
        assert_eq!(execution.expected_cursor(), Some("cursor-a"));
    }

    #[test]
    fn rejects_a_prepared_request_from_another_partition_without_mutation() {
        let mut execution = execution();
        let other = MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new("status:PreLaunch", true).unwrap(),
        );
        let request = other.prepare_page_request(descriptor()).unwrap();

        assert_eq!(
            execution.record_prepared_page(&request, None),
            Err(MarketDiscoveryPreparedPageRequestError::PartitionMismatch {
                expected: "status:Trading".to_owned(),
                actual: "status:PreLaunch".to_owned(),
            })
        );
        assert_eq!(execution.expected_cursor(), None);
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionExecutionStatus::Pending
        );
    }

    #[test]
    fn rejects_a_prepared_request_from_an_independent_matching_execution() {
        let original = execution();
        let mut independent = execution();
        let request = original.prepare_page_request(descriptor()).unwrap();

        assert_eq!(
            independent.record_prepared_page(&request, Some("cursor-a")),
            Err(MarketDiscoveryPreparedPageRequestError::ExecutionMismatch)
        );
        assert_eq!(independent.expected_cursor(), None);
        assert_eq!(
            independent.status(),
            MarketDiscoveryPartitionExecutionStatus::Pending
        );
    }

    #[test]
    fn cloning_an_execution_creates_a_distinct_request_identity() {
        let original = execution();
        let request = original.prepare_page_request(descriptor()).unwrap();
        let mut cloned = original.clone();

        assert_eq!(
            cloned.record_prepared_page(&request, None),
            Err(MarketDiscoveryPreparedPageRequestError::ExecutionMismatch)
        );
        assert_eq!(cloned.expected_cursor(), None);
    }

    #[test]
    fn rejects_preparation_after_completion_or_failure() {
        let mut completed = execution();
        completed.record_page(None, None).unwrap();
        assert_eq!(
            completed.prepare_page_request(descriptor()),
            Err(
                MarketDiscoveryPreparedPageRequestError::PartitionNotPending(
                    MarketDiscoveryPartitionExecutionStatus::Complete
                )
            )
        );

        let mut failed = execution();
        failed.mark_failed().unwrap();
        assert_eq!(
            failed.prepare_page_request(descriptor()),
            Err(
                MarketDiscoveryPreparedPageRequestError::PartitionNotPending(
                    MarketDiscoveryPartitionExecutionStatus::Failed
                )
            )
        );
    }
}
