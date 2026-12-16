//! Validated Bybit Linear discovery pages bound to their prepared requests.

use thiserror::Error;

use candela_domain::{
    instrument::{MarketCatalog, RulesRevision},
    market_data::MarketTimestamp,
};

use crate::{
    MarketDiscoveryBatch, MarketDiscoveryPartitionPlanExecution,
    MarketDiscoveryPartitionPlanExecutionError, MarketDiscoveryPreparedPageRequest,
    MarketDiscoverySnapshotCoordinator, MarketDiscoverySnapshotCoordinatorError,
};

use super::{
    linear::{BybitLinearInstrument, BybitLinearInstruments, BybitLinearParseError},
    linear_query::{BybitLinearInstrumentsPageQuery, BybitLinearInstrumentsPageQueryError},
};

/// One parsed Bybit Linear response page validated against its prepared request.
///
/// The page retains the prepared request's execution identity. It can advance only
/// the matching plan execution, and only after the response category, lifecycle
/// filter, instrument records, and pagination cursor have passed validation.
#[derive(Debug)]
pub struct BybitLinearInstrumentsPage {
    request: MarketDiscoveryPreparedPageRequest,
    response: BybitLinearInstruments,
}

impl BybitLinearInstrumentsPage {
    /// Parses and validates a Bybit Linear response against the exact prepared query.
    pub fn parse(
        json: &str,
        request: &MarketDiscoveryPreparedPageRequest,
    ) -> Result<Self, BybitLinearInstrumentsPageError> {
        let query = BybitLinearInstrumentsPageQuery::from_prepared(request)?;
        let response = BybitLinearInstruments::parse(json)?;
        let expected_status = query.status().as_query_value();

        for instrument in response.instruments() {
            let actual_status = instrument.provider_status();
            if actual_status != expected_status {
                return Err(BybitLinearInstrumentsPageError::StatusFilterMismatch {
                    expected: expected_status.to_owned(),
                    actual: actual_status.to_owned(),
                    symbol: instrument.symbol().as_str().to_owned(),
                });
            }
        }

        let raw_cursor = response.next_page_cursor();
        if !raw_cursor.is_empty() && raw_cursor.trim().is_empty() {
            return Err(BybitLinearInstrumentsPageError::InvalidNextPageCursor);
        }

        Ok(Self {
            request: request.clone(),
            response,
        })
    }

    /// Returns the normalized instruments in provider response order.
    pub fn instruments(&self) -> &[BybitLinearInstrument] {
        self.response.instruments()
    }

    /// Returns the exact opaque cursor for the next page, or `None` at traversal end.
    pub fn next_page_cursor(&self) -> Option<&str> {
        let cursor = self.response.next_page_cursor();
        (!cursor.is_empty()).then_some(cursor)
    }

    /// Converts every instrument in this page into canonical discovery records.
    ///
    /// The complete page is normalized before a batch is returned. If any instrument
    /// cannot be mapped, no partial batch is produced and the partition cursor remains
    /// unchanged. Apply the returned batch successfully before calling Self::record_in.
    pub fn to_discovery_batch(
        &self,
        catalog: &MarketCatalog,
        revision: RulesRevision,
        observed_at: MarketTimestamp,
    ) -> Result<MarketDiscoveryBatch, BybitLinearInstrumentsPageDiscoveryError> {
        let mut discovered = Vec::with_capacity(self.instruments().len());

        for (instrument_index, instrument) in self.instruments().iter().enumerate() {
            let record = super::linear_discovery::to_discovered_instrument(
                instrument,
                catalog,
                revision,
                observed_at,
            )
            .map_err(|source| {
                BybitLinearInstrumentsPageDiscoveryError::Instrument {
                    instrument_index,
                    source,
                }
            })?;
            discovered.push(record);
        }

        Ok(MarketDiscoveryBatch::new(discovered))
    }

    /// Records this validated page against the execution instance that prepared it.
    ///
    /// Replaying the page, using another execution instance, or recording it after
    /// the expected cursor has changed is rejected by the underlying execution.
    pub fn record_in(
        &self,
        execution: &mut MarketDiscoveryPartitionPlanExecution,
    ) -> Result<(), BybitLinearInstrumentsPageError> {
        execution.record_prepared_page(&self.request, self.next_page_cursor())?;
        Ok(())
    }

    /// Records this validated page through the snapshot coordinator that prepared it.
    ///
    /// The coordinator verifies the operation descriptor, partition, execution
    /// identity, and expected cursor before advancing. Callers must successfully
    /// apply any converted discovery batch before invoking this transition.
    pub fn record_in_coordinator(
        &self,
        coordinator: &mut MarketDiscoverySnapshotCoordinator,
    ) -> Result<(), BybitLinearInstrumentsPageError> {
        coordinator.record_prepared_page(&self.request, self.next_page_cursor())?;
        Ok(())
    }
}

/// A validated Bybit Linear page could not be normalized into canonical discovery records.
#[derive(Clone, Debug, Error, PartialEq)]
pub enum BybitLinearInstrumentsPageDiscoveryError {
    /// One provider instrument could not be mapped to a canonical discovery record.
    #[error("Bybit Linear page instrument {instrument_index} could not be normalized: {source}")]
    Instrument {
        /// Zero-based index in the provider response page.
        instrument_index: usize,
        /// Underlying canonical mapping failure.
        #[source]
        source: super::linear_discovery::BybitLinearDiscoveryError,
    },
}

/// A Bybit Linear response page did not satisfy its prepared request contract.
#[derive(Debug, Error)]
pub enum BybitLinearInstrumentsPageError {
    /// The prepared request is not a supported Bybit Linear status-filter query.
    #[error(transparent)]
    Query(#[from] BybitLinearInstrumentsPageQueryError),
    /// The provider response could not be parsed or normalized.
    #[error(transparent)]
    Response(#[from] BybitLinearParseError),
    /// A response instrument does not match the status filter used for this page.
    #[error(
        "Bybit Linear response status mismatch for {symbol}: expected {expected}, received {actual}"
    )]
    StatusFilterMismatch {
        /// Status requested by the prepared page query.
        expected: String,
        /// Status returned on the instrument record.
        actual: String,
        /// Exact provider symbol on the mismatched record.
        symbol: String,
    },
    /// A non-empty cursor containing only whitespace cannot advance pagination.
    #[error("Bybit Linear response contains a whitespace-only nextPageCursor")]
    InvalidNextPageCursor,
    /// The validated page could not advance its prepared plan execution.
    #[error(transparent)]
    Execution(#[from] MarketDiscoveryPartitionPlanExecutionError),
    /// The snapshot coordinator rejected the prepared page transition.
    #[error(transparent)]
    Coordinator(#[from] MarketDiscoverySnapshotCoordinatorError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope,
        MarketDiscoveryLifecycleCoverage, MarketDiscoveryMarketFamily,
        MarketDiscoveryPartitionPlanExecution, MarketDiscoveryQueryDescriptor,
        MarketDiscoveryQueryParameter, MarketDiscoveryScope, MarketDiscoverySnapshotCoordinator,
        bybit_linear_partition_plan,
    };
    use candela_domain::market::Exchange;

    fn prepared(
        status: &str,
    ) -> (
        MarketDiscoveryPartitionPlanExecution,
        MarketDiscoveryPreparedPageRequest,
    ) {
        let plan = bybit_linear_partition_plan().unwrap();
        let execution = MarketDiscoveryPartitionPlanExecution::new(&plan);
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::LinearDerivatives,
            MarketDiscoveryCoverage::Filtered,
        );
        let effective = MarketDiscoveryEffectiveQueryScope::new(
            scope,
            [
                MarketDiscoveryQueryParameter::new("category", "linear").unwrap(),
                MarketDiscoveryQueryParameter::new("limit", "1000").unwrap(),
                MarketDiscoveryQueryParameter::new("status", status).unwrap(),
            ],
        )
        .unwrap();
        let descriptor = MarketDiscoveryQueryDescriptor::new(
            crate::BYBIT_LINEAR_INSTRUMENTS_OPERATION_ID,
            effective,
        )
        .unwrap();
        let partition_id = format!("status:{status}");
        let request = execution
            .partition(&partition_id)
            .unwrap()
            .prepare_page_request(descriptor)
            .unwrap();
        (execution, request)
    }

    fn coordinator(status: &str) -> MarketDiscoverySnapshotCoordinator {
        let plan = bybit_linear_partition_plan().unwrap();
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::LinearDerivatives,
            MarketDiscoveryCoverage::Filtered,
        );
        let effective = MarketDiscoveryEffectiveQueryScope::new(
            scope,
            [
                MarketDiscoveryQueryParameter::new("category", "linear").unwrap(),
                MarketDiscoveryQueryParameter::new("limit", "1000").unwrap(),
                MarketDiscoveryQueryParameter::new("status", status).unwrap(),
            ],
        )
        .unwrap();
        let descriptor = MarketDiscoveryQueryDescriptor::new(
            crate::BYBIT_LINEAR_INSTRUMENTS_OPERATION_ID,
            effective,
        )
        .unwrap();
        MarketDiscoverySnapshotCoordinator::new(
            descriptor,
            &plan,
            MarketDiscoveryLifecycleCoverage::new([
                candela_domain::instrument::TradingStatus::Trading,
            ])
            .unwrap(),
            None,
        )
    }

    fn response(status: &str, cursor: &str) -> String {
        format!(
            r#"{{"retCode":0,"retMsg":"OK","result":{{"category":"linear","nextPageCursor":"{cursor}","list":[{{"symbol":"BTCUSDT","baseCoin":"BTC","quoteCoin":"USDT","contractType":"LinearPerpetual","status":"{status}"}}]}}}}"#
        )
    }

    #[test]
    fn parses_a_matching_status_page_and_preserves_opaque_cursor() {
        let (mut execution, request) = prepared("Trading");
        let cursor = "first%3DBTCUSDT%26last%3DBTCUSDT";
        let page =
            BybitLinearInstrumentsPage::parse(&response("Trading", cursor), &request).unwrap();

        assert_eq!(page.instruments().len(), 1);
        assert_eq!(page.instruments()[0].provider_status(), "Trading");
        assert_eq!(page.next_page_cursor(), Some(cursor));
        page.record_in(&mut execution).unwrap();
        assert_eq!(
            execution
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            Some(cursor)
        );
    }

    #[test]
    fn empty_cursor_marks_the_partition_complete() {
        let (mut execution, request) = prepared("Trading");
        let page = BybitLinearInstrumentsPage::parse(&response("Trading", ""), &request).unwrap();

        assert_eq!(page.next_page_cursor(), None);
        page.record_in(&mut execution).unwrap();
        assert_eq!(
            execution.partition("status:Trading").unwrap().status(),
            crate::MarketDiscoveryPartitionExecutionStatus::Complete
        );
    }

    #[test]
    fn records_a_validated_page_through_its_snapshot_coordinator() {
        let mut coordinator = coordinator("Trading");
        let request = coordinator.prepare_page_request("status:Trading").unwrap();
        let cursor = "first%3DBTCUSDT%26last%3DBTCUSDT";
        let page =
            BybitLinearInstrumentsPage::parse(&response("Trading", cursor), &request).unwrap();

        page.record_in_coordinator(&mut coordinator).unwrap();
        assert_eq!(
            coordinator
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            Some(cursor)
        );
        assert!(matches!(
            page.record_in_coordinator(&mut coordinator),
            Err(BybitLinearInstrumentsPageError::Coordinator(_))
        ));
        assert_eq!(
            coordinator
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            Some(cursor)
        );
    }

    #[test]
    fn rejects_recording_a_page_through_an_independent_snapshot_coordinator() {
        let origin = coordinator("Trading");
        let request = origin.prepare_page_request("status:Trading").unwrap();
        let page =
            BybitLinearInstrumentsPage::parse(&response("Trading", "cursor-a"), &request).unwrap();
        let mut independent = coordinator("Trading");

        assert!(matches!(
            page.record_in_coordinator(&mut independent),
            Err(BybitLinearInstrumentsPageError::Coordinator(_))
        ));
        assert_eq!(
            independent
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            None
        );
    }

    #[test]
    fn rejects_a_response_containing_an_instrument_outside_the_requested_status() {
        let (_execution, request) = prepared("Trading");

        assert!(matches!(
            BybitLinearInstrumentsPage::parse(&response("PendingOpen", ""), &request),
            Err(BybitLinearInstrumentsPageError::StatusFilterMismatch {
                expected,
                actual,
                symbol,
            }) if expected == "Trading" && actual == "PendingOpen" && symbol == "BTCUSDT"
        ));
    }

    #[test]
    fn rejects_whitespace_only_cursor_before_execution_mutation() {
        let (execution, request) = prepared("Trading");

        assert!(matches!(
            BybitLinearInstrumentsPage::parse(&response("Trading", "   "), &request),
            Err(BybitLinearInstrumentsPageError::InvalidNextPageCursor)
        ));
        assert_eq!(
            execution
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            None
        );
    }

    #[test]
    fn rejects_replay_after_the_first_page_advances_execution() {
        let (mut execution, request) = prepared("Trading");
        let page =
            BybitLinearInstrumentsPage::parse(&response("Trading", "cursor-a"), &request).unwrap();
        page.record_in(&mut execution).unwrap();

        assert!(matches!(
            page.record_in(&mut execution),
            Err(BybitLinearInstrumentsPageError::Execution(_))
        ));
        assert_eq!(
            execution
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            Some("cursor-a")
        );
    }

    #[test]
    fn rejects_recording_against_a_different_plan_execution() {
        let (_original_execution, request) = prepared("Trading");
        let page =
            BybitLinearInstrumentsPage::parse(&response("Trading", "cursor-a"), &request).unwrap();
        let plan = bybit_linear_partition_plan().unwrap();
        let mut other_execution = MarketDiscoveryPartitionPlanExecution::new(&plan);

        assert!(matches!(
            page.record_in(&mut other_execution),
            Err(BybitLinearInstrumentsPageError::Execution(_))
        ));
        assert_eq!(
            other_execution
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            None
        );
    }
    #[test]
    fn rejects_api_errors_and_wrong_response_category() {
        let (_execution, request) = prepared("Trading");
        let api_error = r#"{"retCode":10001,"retMsg":"Invalid request"}"#;
        assert!(matches!(
            BybitLinearInstrumentsPage::parse(api_error, &request),
            Err(BybitLinearInstrumentsPageError::Response(_))
        ));

        let wrong_category = response("Trading", "").replace("\"linear\"", "\"inverse\"");
        assert!(matches!(
            BybitLinearInstrumentsPage::parse(&wrong_category, &request),
            Err(BybitLinearInstrumentsPageError::Response(_))
        ));
    }
}
