//! Per-partition execution state and opaque cursor-chain validation.

use std::{collections::BTreeSet, sync::Arc};

use crate::MarketDiscoveryPartition;

/// Terminal or in-progress state for one declared discovery partition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarketDiscoveryPartitionExecutionStatus {
    /// The partition still has pages to fetch.
    Pending,
    /// The provider explicitly terminated the cursor chain.
    Complete,
    /// A caller reported a request or response failure.
    Failed,
}

/// Tracks traversal of one partition without making claims about market coverage.
///
/// The expected cursor is the exact opaque token the caller must use for the next
/// request. `None` represents the first request or an explicitly terminated chain;
/// an empty string is never treated as a terminal marker. A failed execution is
/// terminal; retrying requires a new execution value. Cloning this value forks
/// its cursor state into an independent execution lineage, so prepared requests
/// created before the clone cannot advance the clone.
#[derive(Debug, Eq, PartialEq)]
pub struct MarketDiscoveryPartitionExecution {
    partition: MarketDiscoveryPartition,
    pub(crate) identity: Arc<()>,
    expected_cursor: Option<String>,
    seen_cursors: BTreeSet<String>,
    status: MarketDiscoveryPartitionExecutionStatus,
}

impl Clone for MarketDiscoveryPartitionExecution {
    fn clone(&self) -> Self {
        Self {
            partition: self.partition.clone(),
            identity: Arc::new(()),
            expected_cursor: self.expected_cursor.clone(),
            seen_cursors: self.seen_cursors.clone(),
            status: self.status,
        }
    }
}

impl MarketDiscoveryPartitionExecution {
    /// Starts a new traversal at the first page of the declared partition.
    pub fn new(partition: MarketDiscoveryPartition) -> Self {
        Self {
            partition,
            identity: Arc::new(()),
            expected_cursor: None,
            seen_cursors: BTreeSet::new(),
            status: MarketDiscoveryPartitionExecutionStatus::Pending,
        }
    }

    /// Returns the declaration whose pages are being traversed.
    pub fn partition(&self) -> &MarketDiscoveryPartition {
        &self.partition
    }

    /// Returns the exact cursor required for the next request, if any.
    pub fn expected_cursor(&self) -> Option<&str> {
        self.expected_cursor.as_deref()
    }

    /// Returns the current execution state.
    pub const fn status(&self) -> MarketDiscoveryPartitionExecutionStatus {
        self.status
    }

    /// Records one successfully fetched page and validates its cursor transition.
    ///
    /// `requested_cursor` must be exactly the cursor currently expected by this
    /// execution. `next_cursor == None` is the provider's explicit terminal signal.
    /// The state is unchanged whenever validation fails.
    pub fn record_page(
        &mut self,
        requested_cursor: Option<&str>,
        next_cursor: Option<&str>,
    ) -> Result<(), MarketDiscoveryPartitionExecutionError> {
        self.ensure_pending()?;

        if requested_cursor != self.expected_cursor() {
            return Err(
                MarketDiscoveryPartitionExecutionError::UnexpectedRequestCursor {
                    expected: self.expected_cursor.clone(),
                    actual: requested_cursor.map(str::to_owned),
                },
            );
        }

        if next_cursor.is_some_and(|cursor| cursor.trim().is_empty()) {
            return Err(MarketDiscoveryPartitionExecutionError::EmptyCursor);
        }

        if let Some(cursor) = next_cursor
            && self.seen_cursors.contains(cursor)
        {
            return Err(MarketDiscoveryPartitionExecutionError::RepeatedCursor(
                cursor.to_owned(),
            ));
        }
        if let Some(cursor) = requested_cursor {
            self.seen_cursors.insert(cursor.to_owned());
        }

        self.expected_cursor = next_cursor.map(str::to_owned);
        if let Some(cursor) = next_cursor {
            self.seen_cursors.insert(cursor.to_owned());
        } else {
            self.status = MarketDiscoveryPartitionExecutionStatus::Complete;
        }

        Ok(())
    }

    /// Marks this traversal as failed after the caller encounters a request or
    /// response error. The underlying provider error remains caller-owned.
    pub fn mark_failed(&mut self) -> Result<(), MarketDiscoveryPartitionExecutionError> {
        self.ensure_pending()?;
        self.status = MarketDiscoveryPartitionExecutionStatus::Failed;
        Ok(())
    }

    fn ensure_pending(&self) -> Result<(), MarketDiscoveryPartitionExecutionError> {
        if self.status == MarketDiscoveryPartitionExecutionStatus::Pending {
            Ok(())
        } else {
            Err(MarketDiscoveryPartitionExecutionError::AlreadyTerminal(
                self.status,
            ))
        }
    }
}

/// Invalid state transition while traversing one discovery partition.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryPartitionExecutionError {
    /// The caller attempted to fetch a page with a cursor other than the expected one.
    #[error("market discovery request cursor does not match the expected cursor")]
    UnexpectedRequestCursor {
        /// Cursor expected by this execution.
        expected: Option<String>,
        /// Cursor supplied for the request.
        actual: Option<String>,
    },
    /// A continuation cursor was present but empty or whitespace-only.
    #[error("market discovery continuation cursor must not be empty")]
    EmptyCursor,
    /// The provider returned a cursor already visited in this chain.
    #[error("market discovery continuation cursor was repeated: {0}")]
    RepeatedCursor(String),
    /// The caller attempted to mutate an already completed or failed execution.
    #[error("market discovery partition execution is already terminal: {0:?}")]
    AlreadyTerminal(MarketDiscoveryPartitionExecutionStatus),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn execution() -> MarketDiscoveryPartitionExecution {
        MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
        )
    }

    #[test]
    fn traverses_multiple_pages_until_explicit_termination() {
        let mut execution = execution();

        execution.record_page(None, Some("cursor-a")).unwrap();
        assert_eq!(execution.expected_cursor(), Some("cursor-a"));
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionExecutionStatus::Pending
        );

        execution
            .record_page(Some("cursor-a"), Some("cursor-b"))
            .unwrap();
        assert_eq!(execution.expected_cursor(), Some("cursor-b"));

        execution.record_page(Some("cursor-b"), None).unwrap();
        assert_eq!(execution.expected_cursor(), None);
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionExecutionStatus::Complete
        );
    }

    #[test]
    fn rejects_unexpected_request_cursor_without_mutating_state() {
        let mut execution = execution();

        assert_eq!(
            execution.record_page(Some("wrong"), Some("cursor-a")),
            Err(
                MarketDiscoveryPartitionExecutionError::UnexpectedRequestCursor {
                    expected: None,
                    actual: Some("wrong".to_owned()),
                }
            )
        );
        assert_eq!(execution.expected_cursor(), None);
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionExecutionStatus::Pending
        );
    }

    #[test]
    fn rejects_empty_continuation_cursor_without_mutating_state() {
        for cursor in ["", " \t\n"] {
            let mut execution = execution();
            assert_eq!(
                execution.record_page(None, Some(cursor)),
                Err(MarketDiscoveryPartitionExecutionError::EmptyCursor)
            );
            assert_eq!(execution.expected_cursor(), None);
            assert_eq!(
                execution.status(),
                MarketDiscoveryPartitionExecutionStatus::Pending
            );
        }
    }

    #[test]
    fn rejects_immediate_and_non_adjacent_cursor_cycles() {
        let mut immediate = execution();
        immediate.record_page(None, Some("cursor-a")).unwrap();
        assert_eq!(
            immediate.record_page(Some("cursor-a"), Some("cursor-a")),
            Err(MarketDiscoveryPartitionExecutionError::RepeatedCursor(
                "cursor-a".to_owned()
            ))
        );
        assert_eq!(immediate.expected_cursor(), Some("cursor-a"));

        let mut cycle = execution();
        cycle.record_page(None, Some("cursor-a")).unwrap();
        cycle
            .record_page(Some("cursor-a"), Some("cursor-b"))
            .unwrap();
        assert_eq!(
            cycle.record_page(Some("cursor-b"), Some("cursor-a")),
            Err(MarketDiscoveryPartitionExecutionError::RepeatedCursor(
                "cursor-a".to_owned()
            ))
        );
        assert_eq!(cycle.expected_cursor(), Some("cursor-b"));
    }

    #[test]
    fn completion_is_terminal() {
        let mut execution = execution();
        execution.record_page(None, None).unwrap();

        assert_eq!(
            execution.record_page(None, None),
            Err(MarketDiscoveryPartitionExecutionError::AlreadyTerminal(
                MarketDiscoveryPartitionExecutionStatus::Complete
            ))
        );
    }

    #[test]
    fn failure_is_terminal_and_keeps_current_cursor() {
        let mut execution = execution();
        execution.record_page(None, Some("cursor-a")).unwrap();
        execution.mark_failed().unwrap();

        assert_eq!(execution.expected_cursor(), Some("cursor-a"));
        assert_eq!(
            execution.status(),
            MarketDiscoveryPartitionExecutionStatus::Failed
        );
        assert_eq!(
            execution.record_page(Some("cursor-a"), None),
            Err(MarketDiscoveryPartitionExecutionError::AlreadyTerminal(
                MarketDiscoveryPartitionExecutionStatus::Failed
            ))
        );
        assert_eq!(
            execution.mark_failed(),
            Err(MarketDiscoveryPartitionExecutionError::AlreadyTerminal(
                MarketDiscoveryPartitionExecutionStatus::Failed
            ))
        );
    }

    #[test]
    fn preserves_non_empty_opaque_cursor_exactly() {
        let mut execution = execution();
        execution.record_page(None, Some(" cursor/a ")).unwrap();

        assert_eq!(execution.expected_cursor(), Some(" cursor/a "));
    }
}
