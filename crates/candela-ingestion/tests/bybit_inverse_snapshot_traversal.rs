//! Integration contract for complete Bybit Inverse lifecycle traversal.

use candela_ingestion::{
    MarketDiscoveryPartitionExecutionStatus, MarketDiscoveryPartitionPlanExecutionStatus,
    providers::bybit::{
        inverse_page::BybitInverseInstrumentsPage, inverse_query::BybitInverseInstrumentsPageQuery,
        inverse_snapshot::snapshot_coordinator,
    },
};

fn response(next_cursor: &str) -> String {
    format!(
        r#"{{"retCode":0,"retMsg":"OK","result":{{"category":"inverse","nextPageCursor":"{next_cursor}","list":[]}}}}"#
    )
}

#[test]
fn traverses_every_required_lifecycle_partition_through_validated_pages() {
    let mut coordinator = snapshot_coordinator().unwrap();
    let expected_partitions = [
        "status:PreLaunch",
        "status:Trading",
        "status:PendingOpen",
        "status:Settling",
        "status:Delivering",
        "status:Closed",
    ];

    assert_eq!(
        coordinator
            .partitions()
            .iter()
            .map(|partition| partition.partition().id())
            .collect::<Vec<_>>(),
        expected_partitions
    );
    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Pending
    );

    for (index, partition_id) in expected_partitions.iter().enumerate() {
        let status = partition_id.strip_prefix("status:").unwrap();
        let next_cursor = format!("cursor-{status}-next");

        let first_request = coordinator.prepare_page_request(partition_id).unwrap();
        let query = BybitInverseInstrumentsPageQuery::from_prepared(&first_request).unwrap();
        assert_eq!(query.status().as_query_value(), status);

        let first_page =
            BybitInverseInstrumentsPage::parse(&response(&next_cursor), &first_request).unwrap();

        assert_eq!(first_page.next_page_cursor(), Some(next_cursor.as_str()));
        first_page.record_in_coordinator(&mut coordinator).unwrap();
        assert_eq!(
            coordinator
                .partition(partition_id)
                .unwrap()
                .expected_cursor(),
            Some(next_cursor.as_str())
        );
        assert_eq!(
            coordinator.partition(partition_id).unwrap().status(),
            MarketDiscoveryPartitionExecutionStatus::Pending
        );

        let terminal_request = coordinator.prepare_page_request(partition_id).unwrap();
        let terminal_query =
            BybitInverseInstrumentsPageQuery::from_prepared(&terminal_request).unwrap();
        assert_eq!(terminal_query.status().as_query_value(), status);
        assert_eq!(terminal_query.cursor(), Some(next_cursor.as_str()));

        let terminal_page =
            BybitInverseInstrumentsPage::parse(&response(""), &terminal_request).unwrap();

        assert_eq!(terminal_page.next_page_cursor(), None);
        terminal_page
            .record_in_coordinator(&mut coordinator)
            .unwrap();
        assert_eq!(
            coordinator
                .partition(partition_id)
                .unwrap()
                .expected_cursor(),
            None
        );
        assert_eq!(
            coordinator.partition(partition_id).unwrap().status(),
            MarketDiscoveryPartitionExecutionStatus::Complete
        );

        if index + 1 < expected_partitions.len() {
            assert_eq!(
                coordinator.status(),
                MarketDiscoveryPartitionPlanExecutionStatus::Pending
            );
        }
    }

    assert_eq!(
        coordinator.status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Complete
    );

    let assessment = coordinator.assess_snapshot();
    assert_eq!(
        assessment.traversal_status(),
        MarketDiscoveryPartitionPlanExecutionStatus::Complete
    );
    assert!(
        assessment
            .lifecycle_coverage()
            .expected_states_not_declared()
            .is_empty()
    );
    assert!(
        assessment
            .lifecycle_coverage()
            .expected_states_without_evidence()
            .is_empty()
    );
    assert!(assessment.consistency_evidence().is_none());
}
