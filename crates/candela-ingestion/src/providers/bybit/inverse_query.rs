//! Typed construction of Bybit V5 Inverse instruments-info page queries.

use crate::{
    MarketDiscoveryCoverage, MarketDiscoveryMarketFamily, MarketDiscoveryPreparedPageRequest,
};
use candela_domain::market::Exchange;

/// Stable operation identifier for Bybit V5 Inverse instruments metadata.
pub const BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID: &str = "bybit:v5:market:instruments-info:inverse";
/// Bybit V5 instruments-info endpoint path.
pub const BYBIT_INSTRUMENTS_INFO_PATH: &str = "/v5/market/instruments-info";
/// Maximum page size documented by Bybit for instruments-info.
pub const BYBIT_INSTRUMENTS_INFO_MAX_LIMIT: u16 = 1_000;

/// Provider lifecycle filter accepted by Bybit Inverse instruments-info.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BybitInverseInstrumentStatus {
    /// Pre-market contract lifecycle.
    PreLaunch,
    /// Contract is available for trading.
    Trading,
    /// Contract is awaiting opening.
    PendingOpen,
    /// Contract is settling.
    Settling,
    /// Contract is delivering.
    Delivering,
    /// Contract is closed.
    Closed,
}

impl BybitInverseInstrumentStatus {
    /// Returns the exact provider query value.
    pub const fn as_query_value(self) -> &'static str {
        match self {
            Self::PreLaunch => "PreLaunch",
            Self::Trading => "Trading",
            Self::PendingOpen => "PendingOpen",
            Self::Settling => "Settling",
            Self::Delivering => "Delivering",
            Self::Closed => "Closed",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "PreLaunch" => Some(Self::PreLaunch),
            "Trading" => Some(Self::Trading),
            "PendingOpen" => Some(Self::PendingOpen),
            "Settling" => Some(Self::Settling),
            "Delivering" => Some(Self::Delivering),
            "Closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// A validated provider-specific query for one Bybit Inverse instruments-info page.
///
/// The lifecycle status is derived from the prepared partition identifier, allowing all
/// partitions to share one operation descriptor. The cursor is copied unchanged from the
/// prepared request. Query serialization and URL encoding belong to the HTTP adapter; this
/// value does not perform network I/O or claim that a request was dispatched.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BybitInverseInstrumentsPageQuery {
    status: BybitInverseInstrumentStatus,
    cursor: Option<String>,
}

impl BybitInverseInstrumentsPageQuery {
    /// Constructs a Bybit Inverse page query from a prepared discovery request.
    ///
    /// Requires an explicitly filtered lifecycle partition. This avoids Bybit's
    /// implicit default, which returns only Trading and PendingOpen instruments.
    /// The exact status is read from the partition identifier, not the shared operation descriptor.
    pub fn from_prepared(
        prepared: &MarketDiscoveryPreparedPageRequest,
    ) -> Result<Self, BybitInverseInstrumentsPageQueryError> {
        let descriptor = prepared.descriptor();
        if descriptor.operation_id() != BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID {
            return Err(BybitInverseInstrumentsPageQueryError::OperationMismatch);
        }

        let effective = descriptor.effective_scope();
        let scope = effective.scope();
        if scope.exchange() != Exchange::Bybit {
            return Err(BybitInverseInstrumentsPageQueryError::WrongExchange);
        }
        if scope.market_family() != MarketDiscoveryMarketFamily::InverseDerivatives {
            return Err(BybitInverseInstrumentsPageQueryError::WrongMarketFamily);
        }
        if scope.coverage() != MarketDiscoveryCoverage::Filtered {
            return Err(BybitInverseInstrumentsPageQueryError::ScopeMustBeFiltered);
        }

        for parameter in effective.parameters() {
            if !matches!(parameter.key(), "category" | "limit") {
                return Err(BybitInverseInstrumentsPageQueryError::UnexpectedParameter(
                    parameter.key().to_owned(),
                ));
            }
        }
        if effective.parameter("category") != Some("inverse") {
            return Err(BybitInverseInstrumentsPageQueryError::InvalidCategory);
        }
        if effective.parameter("limit") != Some("1000") {
            return Err(BybitInverseInstrumentsPageQueryError::InvalidLimit);
        }

        let raw_status = prepared
            .partition_id()
            .strip_prefix("status:")
            .ok_or(BybitInverseInstrumentsPageQueryError::MissingStatus)?;
        let status = BybitInverseInstrumentStatus::parse(raw_status).ok_or_else(|| {
            BybitInverseInstrumentsPageQueryError::UnsupportedStatus(raw_status.to_owned())
        })?;

        Ok(Self {
            status,
            cursor: prepared.requested_cursor().map(str::to_owned),
        })
    }

    /// Returns the endpoint path without a host or query string.
    pub const fn endpoint_path(&self) -> &'static str {
        BYBIT_INSTRUMENTS_INFO_PATH
    }

    /// Returns the exact lifecycle status filter.
    pub const fn status(&self) -> BybitInverseInstrumentStatus {
        self.status
    }

    /// Returns the opaque cursor to serialize, if this is a subsequent page.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// Returns non-secret query parameters in deterministic provider order.
    ///
    /// The cursor is returned byte-for-byte as received from the prepared request;
    /// the HTTP layer must URL-encode it exactly once when serializing the query.
    pub fn query_parameters(&self) -> Vec<(String, String)> {
        let mut parameters = vec![
            ("category".to_owned(), "inverse".to_owned()),
            (
                "limit".to_owned(),
                BYBIT_INSTRUMENTS_INFO_MAX_LIMIT.to_string(),
            ),
            ("status".to_owned(), self.status.as_query_value().to_owned()),
        ];
        if let Some(cursor) = &self.cursor {
            parameters.push(("cursor".to_owned(), cursor.clone()));
        }
        parameters
    }
}

/// A prepared request does not match the Bybit Inverse instruments-info contract.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BybitInverseInstrumentsPageQueryError {
    /// The operation identifier belongs to another provider operation.
    #[error("prepared operation is not Bybit V5 Inverse instruments-info")]
    OperationMismatch,
    /// The declared exchange is not Bybit.
    #[error("Bybit Inverse instruments-info requires the Bybit exchange scope")]
    WrongExchange,
    /// The declared market family is not Inverse derivatives.
    #[error("Bybit Inverse instruments-info requires the Inverse derivatives scope")]
    WrongMarketFamily,
    /// A lifecycle-filtered page must not claim full query coverage.
    #[error("Bybit lifecycle status partitions must declare filtered query coverage")]
    ScopeMustBeFiltered,
    /// The declared query contains a parameter unsupported by this operation.
    #[error("unsupported Bybit Inverse instruments-info query parameter {0}")]
    UnexpectedParameter(String),
    /// The category must be exactly inverse.
    #[error("Bybit Inverse instruments-info requires category=inverse")]
    InvalidCategory,
    /// The page size must be the documented maximum of 1000.
    #[error("Bybit Inverse instruments-info requires limit=1000")]
    InvalidLimit,
    /// The prepared partition identifier must declare a lifecycle status.
    #[error("Bybit Inverse prepared partition requires an explicit status identifier")]
    MissingStatus,
    /// The provider status is not recognized by this adapter contract.
    #[error("unsupported Bybit Inverse instruments-info status {0}")]
    UnsupportedStatus(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MarketDiscoveryEffectiveQueryScope, MarketDiscoveryPartition,
        MarketDiscoveryQueryDescriptor, MarketDiscoveryQueryParameter, MarketDiscoveryScope,
    };

    fn prepared(status: &str, cursor: Option<&str>) -> MarketDiscoveryPreparedPageRequest {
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
        let descriptor =
            MarketDiscoveryQueryDescriptor::new(BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID, effective)
                .unwrap();
        let execution = crate::MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new(format!("status:{status}"), true).unwrap(),
        );
        let mut execution = execution;
        if let Some(cursor) = cursor {
            execution.record_page(None, Some(cursor)).unwrap();
        }
        execution.prepare_page_request(descriptor).unwrap()
    }

    #[test]
    fn constructs_first_page_with_explicit_status_and_maximum_limit() {
        let query =
            BybitInverseInstrumentsPageQuery::from_prepared(&prepared("Trading", None)).unwrap();

        assert_eq!(query.endpoint_path(), "/v5/market/instruments-info");
        assert_eq!(query.status(), BybitInverseInstrumentStatus::Trading);
        assert_eq!(query.cursor(), None);
        assert_eq!(
            query.query_parameters(),
            vec![
                ("category".to_owned(), "inverse".to_owned()),
                ("limit".to_owned(), "1000".to_owned()),
                ("status".to_owned(), "Trading".to_owned()),
            ]
        );
    }

    #[test]
    fn preserves_provider_cursor_exactly_for_follow_up_pages() {
        let cursor = "first%3DBTCUSDT%26last%3DETHUSDT";
        let query =
            BybitInverseInstrumentsPageQuery::from_prepared(&prepared("Trading", Some(cursor)))
                .unwrap();

        assert_eq!(query.cursor(), Some(cursor));
        assert_eq!(
            query.query_parameters()[3],
            ("cursor".to_owned(), cursor.to_owned())
        );
    }

    #[test]
    fn rejects_a_partition_without_an_explicit_lifecycle_status() {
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
        let descriptor =
            MarketDiscoveryQueryDescriptor::new(BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID, effective)
                .unwrap();
        let execution = crate::MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new("all", true).unwrap(),
        );
        let request = execution.prepare_page_request(descriptor).unwrap();

        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::MissingStatus)
        );
    }

    #[test]
    fn rejects_base_coin_and_other_unmodeled_filters() {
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
                MarketDiscoveryQueryParameter::new("baseCoin", "BTC").unwrap(),
            ],
        )
        .unwrap();
        let descriptor =
            MarketDiscoveryQueryDescriptor::new(BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID, effective)
                .unwrap();
        let execution = crate::MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
        );
        let request = execution.prepare_page_request(descriptor).unwrap();

        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::UnexpectedParameter(
                "baseCoin".to_owned()
            ))
        );
    }

    #[test]
    fn rejects_status_parameter_from_the_shared_snapshot_descriptor() {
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
                MarketDiscoveryQueryParameter::new("status", "Trading").unwrap(),
            ],
        )
        .unwrap();
        let descriptor =
            MarketDiscoveryQueryDescriptor::new(BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID, effective)
                .unwrap();
        let execution = crate::MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
        );
        let request = execution.prepare_page_request(descriptor).unwrap();

        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::UnexpectedParameter(
                "status".to_owned()
            ))
        );
    }
    #[test]
    fn recognizes_every_documented_inverse_status_filter() {
        for status in [
            "PreLaunch",
            "Trading",
            "PendingOpen",
            "Settling",
            "Delivering",
            "Closed",
        ] {
            assert!(
                BybitInverseInstrumentsPageQuery::from_prepared(&prepared(status, None)).is_ok()
            );
        }
    }

    #[test]
    fn rejects_an_unrecognized_partition_lifecycle_status() {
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
        let descriptor =
            MarketDiscoveryQueryDescriptor::new(BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID, effective)
                .unwrap();
        let execution = crate::MarketDiscoveryPartitionExecution::new(
            MarketDiscoveryPartition::new("status:UnknownProviderState", true).unwrap(),
        );
        let request = execution.prepare_page_request(descriptor).unwrap();
        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::UnsupportedStatus(
                "UnknownProviderState".to_owned()
            ))
        );
    }

    #[test]
    fn rejects_wrong_operation_exchange_family_coverage_category_and_limit() {
        let make_request = |scope, operation_id, category, limit| {
            let effective = MarketDiscoveryEffectiveQueryScope::new(
                scope,
                [
                    MarketDiscoveryQueryParameter::new("category", category).unwrap(),
                    MarketDiscoveryQueryParameter::new("limit", limit).unwrap(),
                ],
            )
            .unwrap();
            let descriptor = MarketDiscoveryQueryDescriptor::new(operation_id, effective).unwrap();
            let execution = crate::MarketDiscoveryPartitionExecution::new(
                MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
            );
            execution.prepare_page_request(descriptor).unwrap()
        };
        let scope = MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::InverseDerivatives,
            MarketDiscoveryCoverage::Filtered,
        );

        let request = make_request(
            scope,
            "bybit:v5:market:instruments-info:linear",
            "inverse",
            "1000",
        );
        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::OperationMismatch)
        );

        let request = make_request(
            MarketDiscoveryScope::new(
                Exchange::Binance,
                MarketDiscoveryMarketFamily::InverseDerivatives,
                MarketDiscoveryCoverage::Filtered,
            ),
            BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
            "inverse",
            "1000",
        );
        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::WrongExchange)
        );

        let request = make_request(
            MarketDiscoveryScope::new(
                Exchange::Bybit,
                MarketDiscoveryMarketFamily::LinearDerivatives,
                MarketDiscoveryCoverage::Filtered,
            ),
            BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
            "inverse",
            "1000",
        );
        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::WrongMarketFamily)
        );

        let request = make_request(
            MarketDiscoveryScope::new(
                Exchange::Bybit,
                MarketDiscoveryMarketFamily::InverseDerivatives,
                MarketDiscoveryCoverage::FullMarket,
            ),
            BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
            "inverse",
            "1000",
        );
        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::ScopeMustBeFiltered)
        );

        let request = make_request(
            scope,
            BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
            "linear",
            "1000",
        );
        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::InvalidCategory)
        );

        let request = make_request(
            scope,
            BYBIT_INVERSE_INSTRUMENTS_OPERATION_ID,
            "inverse",
            "500",
        );
        assert_eq!(
            BybitInverseInstrumentsPageQuery::from_prepared(&request),
            Err(BybitInverseInstrumentsPageQueryError::InvalidLimit)
        );
    }
}
