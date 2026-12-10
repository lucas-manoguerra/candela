//! Typed preparation of one market discovery page query.

use crate::{
    MarketDiscoveryPartitionExecution, MarketDiscoveryPartitionExecutionStatus,
    MarketDiscoveryQueryDescriptor,
};

/// A page query prepared from a pending partition execution.
///
/// This value binds the provider operation and declared scope to the exact
/// partition and cursor expected by the current traversal state. It is an
/// immutable preparation snapshot only: it does not reserve the partition,
/// prove that a request was built or sent, or record a provider response.
/// Callers remain responsible for ensuring the descriptor is compatible with
/// the selected partition and for reporting the response through
/// `MarketDiscoveryPartitionExecution::record_page`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoveryPreparedPageRequest {
    descriptor: MarketDiscoveryQueryDescriptor,
    partition_id: String,
    requested_cursor: Option<String>,
}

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
        })
    }
}

/// Why a page request could not be prepared from a partition execution.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryPreparedPageRequestError {
    /// The partition execution has already completed or failed.
    #[error("cannot prepare a market discovery page request for a terminal partition: {0:?}")]
    PartitionNotPending(MarketDiscoveryPartitionExecutionStatus),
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
