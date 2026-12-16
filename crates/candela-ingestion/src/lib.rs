//! Provider-neutral ingestion boundaries and exchange-specific metadata normalizers.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod market_discovery;
mod market_discovery_effective_query_scope;
mod market_discovery_lifecycle_coverage;
mod market_discovery_lifecycle_coverage_assessment;
mod market_discovery_lifecycle_coverage_evidence;
mod market_discovery_partition;
mod market_discovery_partition_execution;
mod market_discovery_partition_plan;
mod market_discovery_partition_plan_execution;
mod market_discovery_prepared_page_request;
mod market_discovery_query_descriptor;
mod market_discovery_scope;
mod market_discovery_snapshot_assessment;
mod market_discovery_snapshot_consistency;
mod market_discovery_snapshot_coordinator;
pub mod providers;

pub use market_discovery::{
    DiscoveredInstrument, DiscoveryApplyError, DiscoveryApplyOutcome, MarketDiscoveryBatch,
};
pub use market_discovery_effective_query_scope::{
    MarketDiscoveryEffectiveQueryScope, MarketDiscoveryEffectiveQueryScopeError,
    MarketDiscoveryQueryParameter, MarketDiscoveryQueryParameterError,
};
pub use market_discovery_lifecycle_coverage::{
    MarketDiscoveryLifecycleCoverage, MarketDiscoveryLifecycleCoverageError,
};
pub use market_discovery_lifecycle_coverage_assessment::MarketDiscoveryLifecycleCoverageAssessment;
pub use market_discovery_lifecycle_coverage_evidence::{
    MarketDiscoveryLifecycleCoverageEvidence, MarketDiscoveryLifecycleCoverageEvidenceBasis,
    MarketDiscoveryLifecycleCoverageEvidenceError,
};
pub use market_discovery_partition::{MarketDiscoveryPartition, MarketDiscoveryPartitionError};
pub use market_discovery_partition_plan::{
    MarketDiscoveryPartitionPlan, MarketDiscoveryPartitionPlanError,
};
pub use market_discovery_partition_plan_execution::{
    MarketDiscoveryPartitionPlanExecution, MarketDiscoveryPartitionPlanExecutionError,
    MarketDiscoveryPartitionPlanExecutionStatus,
};
pub use market_discovery_prepared_page_request::{
    MarketDiscoveryPreparedPageRequest, MarketDiscoveryPreparedPageRequestError,
};
pub use market_discovery_query_descriptor::{
    MarketDiscoveryQueryDescriptor, MarketDiscoveryQueryDescriptorError,
};

pub use market_discovery_partition_execution::{
    MarketDiscoveryPartitionExecution, MarketDiscoveryPartitionExecutionError,
    MarketDiscoveryPartitionExecutionStatus,
};

pub use market_discovery_scope::{
    MarketDiscoveryCoverage, MarketDiscoveryMarketFamily, MarketDiscoveryScope,
};
pub use market_discovery_snapshot_assessment::MarketDiscoverySnapshotAssessment;
pub use market_discovery_snapshot_consistency::{
    MarketDiscoverySnapshotConsistencyBasis, MarketDiscoverySnapshotConsistencyEvidence,
    MarketDiscoverySnapshotConsistencyEvidenceError,
};
pub use market_discovery_snapshot_coordinator::{
    MarketDiscoverySnapshotCoordinator, MarketDiscoverySnapshotCoordinatorError,
};
pub use providers::binance::coinm_futures::{
    BinanceCoinmFuturesExchangeInfo, BinanceCoinmFuturesInstrument, BinanceCoinmFuturesParseError,
    BinanceCoinmLotSizeFilter, BinanceCoinmPriceFilter,
};
pub use providers::binance::spot::{
    BinanceLotSizeFilter, BinanceNotionalFilter, BinanceNotionalFilterKind, BinancePriceFilter,
    BinanceSpotExchangeInfo, BinanceSpotInstrument, BinanceSpotParseError,
};
pub use providers::binance::um_futures::{
    BinanceUmContractKind, BinanceUmFuturesExchangeInfo, BinanceUmFuturesInstrument,
    BinanceUmFuturesParseError, BinanceUmLotSizeFilter, BinanceUmPriceFilter,
};
pub use providers::bybit::linear::{
    BybitAuctionFeeInfo, BybitLinearContractKind, BybitLinearInstrument, BybitLinearInstruments,
    BybitLinearLeverageFilter, BybitLinearLotSizeFilter, BybitLinearParseError,
    BybitLinearPriceFilter, BybitLinearRiskParameters, BybitPreListingInfo, BybitPreListingPhase,
};
pub use providers::bybit::spot::{
    BybitSpotInstrument, BybitSpotInstruments, BybitSpotLotSizeFilter, BybitSpotParseError,
    BybitSpotPriceFilter, BybitSpotRiskParameters,
};
pub use providers::okx::derivatives::{
    OkxDerivativeInstrument, OkxDerivativeInstruments, OkxDerivativeParseError, OkxDerivativeType,
};
pub use providers::okx::spot::{OkxSpotInstrument, OkxSpotInstruments, OkxSpotParseError};

pub use providers::bybit::spot_discovery::{
    BybitSpotDiscoveryError, to_discovered_instrument as bybit_spot_to_discovered_instrument,
};

pub use providers::bybit::linear_discovery::{
    BybitLinearDiscoveryError, to_discovered_instrument as bybit_linear_to_discovered_instrument,
};

pub use providers::bybit::inverse_discovery::{
    BybitInverseDiscoveryError, to_discovered_instrument as bybit_inverse_to_discovered_instrument,
};

pub use providers::binance::spot_discovery::{
    BinanceSpotDiscoveryError, to_discovered_instrument as binance_spot_to_discovered_instrument,
};

pub use providers::binance::um_discovery::{
    BinanceUmDiscoveryError, to_discovered_instrument as binance_um_to_discovered_instrument,
};

pub use providers::binance::coinm_discovery::{
    BinanceCoinmDiscoveryError, to_discovered_instrument as binance_coinm_to_discovered_instrument,
};

pub use providers::okx::spot_discovery::{
    OkxSpotDiscoveryError, to_discovered_instrument as okx_spot_to_discovered_instrument,
};

pub use providers::okx::derivatives_discovery::{
    OkxDerivativeDiscoveryError,
    to_discovered_instrument as okx_derivative_to_discovered_instrument,
};

pub use providers::bingx::spot_discovery::{
    BingxSpotDiscoveryError, to_discovered_instrument as bingx_spot_to_discovered_instrument,
};

pub use providers::bingx::usdm_discovery::{
    BingxUsdmDiscoveryError, to_discovered_instrument as bingx_usdm_to_discovered_instrument,
};

pub use providers::lbank::spot_discovery::{
    LbankSpotDiscoveryError, to_discovered_instrument as lbank_spot_to_discovered_instrument,
};

pub use providers::bitunix::spot_discovery::{
    BitunixSpotDiscoveryError, to_discovered_instrument as bitunix_spot_to_discovered_instrument,
};

pub use providers::bitunix::futures_discovery::{
    BitunixFuturesDiscoveryError,
    to_discovered_instrument as bitunix_futures_to_discovered_instrument,
};

pub use providers::lbank::linear_discovery::{
    LbankLinearDiscoveryError, to_discovered_instrument as lbank_linear_to_discovered_instrument,
};

pub use providers::bingx::coinm_discovery::{
    BingxCoinmDiscoveryError, to_discovered_instrument as bingx_coinm_to_discovered_instrument,
};

pub use providers::bybit::linear_partition_plan::{
    BYBIT_LINEAR_STATUS_FILTER_SOURCE, BybitLinearPartitionPlanError,
    partition_plan as bybit_linear_partition_plan,
};

pub use providers::bybit::linear_page::{
    BybitLinearInstrumentsPage, BybitLinearInstrumentsPageDiscoveryError,
    BybitLinearInstrumentsPageError,
};

pub use providers::bybit::linear_query::{
    BYBIT_INSTRUMENTS_INFO_MAX_LIMIT, BYBIT_INSTRUMENTS_INFO_PATH,
    BYBIT_LINEAR_INSTRUMENTS_OPERATION_ID, BybitLinearInstrumentStatus,
    BybitLinearInstrumentsPageQuery, BybitLinearInstrumentsPageQueryError,
};
