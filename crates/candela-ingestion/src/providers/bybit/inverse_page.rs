//! Validated Bybit Inverse discovery pages bound to their prepared requests.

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
    inverse::{BybitInverseInstrument, BybitInverseInstruments, BybitInverseParseError},
    inverse_query::{BybitInverseInstrumentsPageQuery, BybitInverseInstrumentsPageQueryError},
};

/// One parsed Bybit Inverse response page validated against its prepared request.
///
/// The page retains the prepared request's execution identity. It can advance only
/// the matching plan execution, and only after the response category, lifecycle
/// filter, instrument records, and pagination cursor have passed validation.
#[derive(Debug)]
pub struct BybitInverseInstrumentsPage {
    request: MarketDiscoveryPreparedPageRequest,
    response: BybitInverseInstruments,
}

impl BybitInverseInstrumentsPage {
    /// Parses and validates a Bybit Inverse response against the exact prepared query.
    pub fn parse(
        json: &str,
        request: &MarketDiscoveryPreparedPageRequest,
    ) -> Result<Self, BybitInverseInstrumentsPageError> {
        let query = BybitInverseInstrumentsPageQuery::from_prepared(request)?;
        let response = BybitInverseInstruments::parse(json)?;
        let expected_status = query.status().as_query_value();

        for instrument in response.instruments() {
            let actual_status = instrument.provider_status();
            if actual_status != expected_status {
                return Err(BybitInverseInstrumentsPageError::StatusFilterMismatch {
                    expected: expected_status.to_owned(),
                    actual: actual_status.to_owned(),
                    symbol: instrument.symbol().as_str().to_owned(),
                });
            }
        }

        let raw_cursor = response.next_page_cursor();
        if !raw_cursor.is_empty() && raw_cursor.trim().is_empty() {
            return Err(BybitInverseInstrumentsPageError::InvalidNextPageCursor);
        }

        Ok(Self {
            request: request.clone(),
            response,
        })
    }

    /// Returns the normalized instruments in provider response order.
    pub fn instruments(&self) -> &[BybitInverseInstrument] {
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
    ) -> Result<MarketDiscoveryBatch, BybitInverseInstrumentsPageDiscoveryError> {
        let mut discovered = Vec::with_capacity(self.instruments().len());

        for (instrument_index, instrument) in self.instruments().iter().enumerate() {
            let record = super::inverse_discovery::to_discovered_instrument(
                instrument,
                catalog,
                revision,
                observed_at,
            )
            .map_err(|source| {
                BybitInverseInstrumentsPageDiscoveryError::Instrument {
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
    ) -> Result<(), BybitInverseInstrumentsPageError> {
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
    ) -> Result<(), BybitInverseInstrumentsPageError> {
        coordinator.record_prepared_page(&self.request, self.next_page_cursor())?;
        Ok(())
    }
}

/// A validated Bybit Inverse page could not be normalized into canonical discovery records.
#[derive(Clone, Debug, Error, PartialEq)]
pub enum BybitInverseInstrumentsPageDiscoveryError {
    /// One provider instrument could not be mapped to a canonical discovery record.
    #[error("Bybit Inverse page instrument {instrument_index} could not be normalized: {source}")]
    Instrument {
        /// Zero-based index in the provider response page.
        instrument_index: usize,
        /// Underlying canonical mapping failure.
        #[source]
        source: super::inverse_discovery::BybitInverseDiscoveryError,
    },
}

/// A Bybit Inverse response page did not satisfy its prepared request contract.
#[derive(Debug, Error)]
pub enum BybitInverseInstrumentsPageError {
    /// The prepared request is not a supported Bybit Inverse status-filter query.
    #[error(transparent)]
    Query(#[from] BybitInverseInstrumentsPageQueryError),
    /// The provider response could not be parsed or normalized.
    #[error(transparent)]
    Response(#[from] BybitInverseParseError),
    /// A response instrument does not match the status filter used for this page.
    #[error(
        "Bybit Inverse response status mismatch for {symbol}: expected {expected}, received {actual}"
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
    #[error("Bybit Inverse response contains a whitespace-only nextPageCursor")]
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
    use super::super::inverse_discovery::test_support::{
        catalog as discovery_catalog, instrument as discovery_instrument, observed_at,
        response as discovery_response, revision,
    };
    use super::*;
    use crate::{
        MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope,
        MarketDiscoveryLifecycleCoverage, MarketDiscoveryMarketFamily,
        MarketDiscoveryPartitionPlanExecution, MarketDiscoveryQueryDescriptor,
        MarketDiscoveryQueryParameter, MarketDiscoveryScope, MarketDiscoverySnapshotCoordinator,
    };
    use candela_domain::market::Exchange;

    fn prepared(
        status: &str,
    ) -> (
        MarketDiscoveryPartitionPlanExecution,
        MarketDiscoveryPreparedPageRequest,
    ) {
        let plan = super::super::inverse_partition_plan::partition_plan().unwrap();
        let execution = MarketDiscoveryPartitionPlanExecution::new(&plan);
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::InverseDerivatives,
            MarketDiscoveryCoverage::Filtered,
        );
        let effective = MarketDiscoveryEffectiveQueryScope::new(
            scope,
            [
                MarketDiscoveryQueryParameter::new("category", "inverse").unwrap(),
                MarketDiscoveryQueryParameter::new("limit", "1000").unwrap(),
            ],
        )
        .unwrap();
        let descriptor = MarketDiscoveryQueryDescriptor::new(
            super::super::inverse_query::BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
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

    fn coordinator() -> MarketDiscoverySnapshotCoordinator {
        let plan = super::super::inverse_partition_plan::partition_plan().unwrap();
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::InverseDerivatives,
            MarketDiscoveryCoverage::Filtered,
        );
        let effective = MarketDiscoveryEffectiveQueryScope::new(
            scope,
            [
                MarketDiscoveryQueryParameter::new("category", "inverse").unwrap(),
                MarketDiscoveryQueryParameter::new("limit", "1000").unwrap(),
            ],
        )
        .unwrap();
        let descriptor = MarketDiscoveryQueryDescriptor::new(
            super::super::inverse_query::BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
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
            r#"{{"retCode":0,"retMsg":"OK","result":{{"category":"inverse","nextPageCursor":"{cursor}","list":[{{"symbol":"BTCUSDT","baseCoin":"BTC","quoteCoin":"USDT","contractType":"InversePerpetual","status":"{status}"}}]}}}}"#
        )
    }

    #[test]
    fn parses_a_matching_status_page_and_preserves_opaque_cursor() {
        let (mut execution, request) = prepared("Trading");
        let cursor = "first%3DBTCUSDT%26last%3DBTCUSDT";
        let page =
            BybitInverseInstrumentsPage::parse(&response("Trading", cursor), &request).unwrap();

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
        let page = BybitInverseInstrumentsPage::parse(&response("Trading", ""), &request).unwrap();

        assert_eq!(page.next_page_cursor(), None);
        page.record_in(&mut execution).unwrap();
        assert_eq!(
            execution.partition("status:Trading").unwrap().status(),
            crate::MarketDiscoveryPartitionExecutionStatus::Complete
        );
    }

    #[test]
    fn records_a_validated_page_through_its_snapshot_coordinator() {
        let mut coordinator = coordinator();
        let request = coordinator.prepare_page_request("status:Trading").unwrap();
        let cursor = "first%3DBTCUSDT%26last%3DBTCUSDT";
        let page =
            BybitInverseInstrumentsPage::parse(&response("Trading", cursor), &request).unwrap();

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
            Err(BybitInverseInstrumentsPageError::Coordinator(_))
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
        let origin = coordinator();
        let request = origin.prepare_page_request("status:Trading").unwrap();
        let page =
            BybitInverseInstrumentsPage::parse(&response("Trading", "cursor-a"), &request).unwrap();
        let mut independent = coordinator();

        assert!(matches!(
            page.record_in_coordinator(&mut independent),
            Err(BybitInverseInstrumentsPageError::Coordinator(_))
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
            BybitInverseInstrumentsPage::parse(&response("PendingOpen", ""), &request),
            Err(BybitInverseInstrumentsPageError::StatusFilterMismatch {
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
            BybitInverseInstrumentsPage::parse(&response("Trading", "   "), &request),
            Err(BybitInverseInstrumentsPageError::InvalidNextPageCursor)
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
            BybitInverseInstrumentsPage::parse(&response("Trading", "cursor-a"), &request).unwrap();
        page.record_in(&mut execution).unwrap();

        assert!(matches!(
            page.record_in(&mut execution),
            Err(BybitInverseInstrumentsPageError::Execution(_))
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
            BybitInverseInstrumentsPage::parse(&response("Trading", "cursor-a"), &request).unwrap();
        let plan = super::super::inverse_partition_plan::partition_plan().unwrap();
        let mut other_execution = MarketDiscoveryPartitionPlanExecution::new(&plan);

        assert!(matches!(
            page.record_in(&mut other_execution),
            Err(BybitInverseInstrumentsPageError::Execution(_))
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
    fn discovery_conversion_returns_no_batch_when_canonical_bindings_are_missing() {
        let (_execution, request) = prepared("Trading");
        let page = BybitInverseInstrumentsPage::parse(&response("Trading", ""), &request).unwrap();
        let catalog = MarketCatalog::new();
        let revision = RulesRevision::new(1).unwrap();
        let observed_at: MarketTimestamp = "2026-12-09T18:00:00Z".parse().unwrap();

        assert!(matches!(
            page.to_discovery_batch(&catalog, revision, observed_at),
            Err(BybitInverseInstrumentsPageDiscoveryError::Instrument {
                instrument_index: 0,
                source: super::super::inverse_discovery::BybitInverseDiscoveryError::UnboundAsset(
                    _
                ),
            })
        ));
    }
    #[test]
    fn rejects_api_errors_and_wrong_response_category() {
        let (_execution, request) = prepared("Trading");
        let api_error = r#"{"retCode":10001,"retMsg":"Invalid request"}"#;
        assert!(matches!(
            BybitInverseInstrumentsPage::parse(api_error, &request),
            Err(BybitInverseInstrumentsPageError::Response(_))
        ));

        let wrong_category = response("Trading", "").replace("\"inverse\"", "\"linear\"");
        assert!(matches!(
            BybitInverseInstrumentsPage::parse(&wrong_category, &request),
            Err(BybitInverseInstrumentsPageError::Response(_))
        ));
    }

    #[test]
    fn converts_and_applies_a_complete_inverse_page_before_recording_its_cursor() {
        let mut coordinator = super::super::inverse_snapshot::snapshot_coordinator().unwrap();
        let request = coordinator.prepare_page_request("status:Trading").unwrap();
        let json = discovery_response(
            &[discovery_instrument(
                "BTCUSD",
                "BTC",
                "InversePerpetual",
                "Trading",
                "BTC",
                None,
            )],
            "cursor-next",
        );
        let page = BybitInverseInstrumentsPage::parse(&json, &request).unwrap();
        let mut catalog = discovery_catalog(true, false);
        let batch = page
            .to_discovery_batch(&catalog, revision(), observed_at())
            .unwrap();

        assert_eq!(batch.len(), 1);
        assert_eq!(
            coordinator
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            None
        );

        let outcome = batch.apply(&mut catalog).unwrap();
        assert_eq!(outcome.records_processed, 1);
        assert_eq!(outcome.listings_processed, 1);
        assert_eq!(outcome.listing_status_registered, 1);
        assert_eq!(outcome.trading_rules_registered, 1);
        assert_eq!(catalog.listing_count(), 1);

        page.record_in_coordinator(&mut coordinator).unwrap();
        assert_eq!(
            coordinator
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            Some("cursor-next")
        );
    }

    #[test]
    fn later_mapping_failure_returns_no_partial_batch_and_does_not_advance_cursor() {
        let coordinator = super::super::inverse_snapshot::snapshot_coordinator().unwrap();
        let request = coordinator.prepare_page_request("status:Trading").unwrap();
        let json = discovery_response(
            &[
                discovery_instrument("BTCUSD", "BTC", "InversePerpetual", "Trading", "BTC", None),
                discovery_instrument(
                    "ETHUSD",
                    "ETH",
                    "UnknownContractType",
                    "Trading",
                    "ETH",
                    None,
                ),
            ],
            "cursor-must-not-advance",
        );
        let page = BybitInverseInstrumentsPage::parse(&json, &request).unwrap();
        let catalog = discovery_catalog(true, false);
        let original_catalog = catalog.clone();

        assert!(matches!(
            page.to_discovery_batch(&catalog, revision(), observed_at()),
            Err(BybitInverseInstrumentsPageDiscoveryError::Instrument {
                instrument_index: 1,
                source: super::super::inverse_discovery::BybitInverseDiscoveryError::UnsupportedContractKind {
                    symbol,
                    ..
                },
            }) if symbol == "ETHUSD"
        ));
        assert_eq!(catalog, original_catalog);
        assert_eq!(
            coordinator
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            None
        );
    }
}
