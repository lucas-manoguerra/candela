//! Single-writer runtime ownership for the canonical market catalog.
//!
//! The actor owns the only mutable catalog instance. GPUI and other consumers
//! communicate through bounded commands and receive immutable owned snapshots.

use std::{
    sync::{
        Arc,
        mpsc::{self, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
};

use candela_domain::{
    instrument::{MarketCatalog, RulesRevision},
    market_data::MarketTimestamp,
};
use candela_ingestion::DiscoveryApplyOutcome;
use thiserror::Error;

use super::super::{
    bybit_discovery::{
        BybitInverseDiscoveryJob, BybitInverseDiscoveryService, BybitInverseDiscoveryServiceError,
        BybitInverseFetchedPage,
    },
    bybit_discovery_application::{BybitInverseDiscoveryApplicationError, apply_fetched_page},
};
use super::CanonicalReferenceData;

const COMMAND_QUEUE_CAPACITY: usize = 8;
const WORKER_THREAD_NAME: &str = "candela-market-catalog";

/// Immutable view of catalog state published by the owner.
#[derive(Clone, Debug)]
pub struct MarketCatalogSnapshot {
    catalog: Arc<MarketCatalog>,
    schema_version: u32,
    provenance_record_count: usize,
    readiness: MarketCatalogReadiness,
}

impl MarketCatalogSnapshot {
    /// Returns the immutable catalog view.
    pub fn catalog(&self) -> &MarketCatalog {
        &self.catalog
    }

    /// Returns the canonical manifest schema version.
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Returns the number of provenance records retained by the owner.
    pub const fn provenance_record_count(&self) -> usize {
        self.provenance_record_count
    }

    /// Returns whether a provider workflow may be submitted.
    pub const fn readiness(&self) -> MarketCatalogReadiness {
        self.readiness
    }
}

/// Whether the current catalog has enough canonical reference data for discovery.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarketCatalogReadiness {
    /// No canonical assets, instruments, or exchange bindings are available.
    CanonicalReferenceDataIncomplete,
    /// The catalog is populated, but no provider workflow has been configured.
    ProviderNotConfigured,
    /// Canonical reference data and a provider workflow are both available.
    Ready,
}

/// Cloneable asynchronous command surface for the catalog owner.
#[derive(Clone)]
pub struct MarketCatalogRuntimeHandle {
    sender: SyncSender<CatalogCommand>,
}

impl MarketCatalogRuntimeHandle {
    /// Requests an immutable snapshot without blocking the caller.
    pub async fn snapshot(&self) -> Result<MarketCatalogSnapshot, MarketCatalogRuntimeError> {
        let (response, receiver) = async_channel::bounded(1);
        self.send(CatalogCommand::Snapshot { response })?;
        receiver
            .recv()
            .await
            .map_err(|_| MarketCatalogRuntimeError::WorkerStopped)
    }

    /// Submits the next provider page through the serialized discovery coordinator.
    pub async fn submit_bybit_inverse_page(
        &self,
        partition_id: impl Into<String>,
    ) -> Result<BybitInverseDiscoveryJob, MarketCatalogRuntimeError> {
        let (response, receiver) = async_channel::bounded(1);
        self.send(CatalogCommand::SubmitPage {
            partition_id: partition_id.into(),
            response,
        })?;
        receiver
            .recv()
            .await
            .map_err(|_| MarketCatalogRuntimeError::WorkerStopped)?
    }

    /// Applies a fetched page and advances its cursor as one serialized operation.
    pub async fn apply_bybit_inverse_page(
        &self,
        fetched: BybitInverseFetchedPage,
        revision: RulesRevision,
        observed_at: MarketTimestamp,
    ) -> Result<DiscoveryApplyOutcome, MarketCatalogRuntimeError> {
        let (response, receiver) = async_channel::bounded(1);
        self.send(CatalogCommand::ApplyPage {
            fetched,
            revision,
            observed_at,
            response,
        })?;
        receiver
            .recv()
            .await
            .map_err(|_| MarketCatalogRuntimeError::WorkerStopped)?
    }

    /// Resolves a failed or abandoned outstanding provider request.
    pub async fn fail_pending_bybit_request(&self) -> Result<(), MarketCatalogRuntimeError> {
        let (response, receiver) = async_channel::bounded(1);
        self.send(CatalogCommand::FailPendingRequest { response })?;
        receiver
            .recv()
            .await
            .map_err(|_| MarketCatalogRuntimeError::WorkerStopped)?
    }

    fn send(&self, command: CatalogCommand) -> Result<(), MarketCatalogRuntimeError> {
        self.sender.try_send(command).map_err(|error| match error {
            TrySendError::Full(_) => MarketCatalogRuntimeError::QueueFull,
            TrySendError::Disconnected(_) => MarketCatalogRuntimeError::WorkerStopped,
        })
    }
}

/// Lifecycle owner for the authoritative in-memory market catalog.
///
/// The catalog and its provenance remain together on one dedicated writer thread.
/// Dropping this handle closes its sender and detaches the worker; it never joins
/// or waits on the GPUI thread. All commands use a finite queue.
pub struct MarketCatalogRuntime {
    handle: MarketCatalogRuntimeHandle,
    worker: Option<JoinHandle<()>>,
    initial_readiness: MarketCatalogReadiness,
}

impl MarketCatalogRuntime {
    /// Starts the owner with fully validated reference data and an optional provider.
    ///
    /// The caller must only provide a provider service after canonical reference
    /// data has been curated. Empty or incomplete reference data always disables
    /// provider operations, even if a service was supplied.
    pub fn start(
        reference_data: CanonicalReferenceData,
        discovery_service: Option<BybitInverseDiscoveryService>,
    ) -> Result<Self, MarketCatalogRuntimeStartError> {
        let catalog = reference_data.catalog();
        let canonical_data_ready = catalog.asset_count() > 0
            && catalog.instrument_count() > 0
            && catalog.asset_reference_count() > 0;
        let initial_readiness = if !canonical_data_ready {
            MarketCatalogReadiness::CanonicalReferenceDataIncomplete
        } else if discovery_service.is_none() {
            MarketCatalogReadiness::ProviderNotConfigured
        } else {
            MarketCatalogReadiness::Ready
        };

        let (sender, receiver) = mpsc::sync_channel(COMMAND_QUEUE_CAPACITY);
        let worker = thread::Builder::new()
            .name(WORKER_THREAD_NAME.to_owned())
            .spawn(move || {
                run_owner(
                    reference_data,
                    discovery_service,
                    canonical_data_ready,
                    receiver,
                );
            })?;

        Ok(Self {
            handle: MarketCatalogRuntimeHandle { sender },
            worker: Some(worker),
            initial_readiness,
        })
    }

    /// Returns a cloneable command handle for application workflows.
    pub fn handle(&self) -> MarketCatalogRuntimeHandle {
        self.handle.clone()
    }

    /// Returns the readiness calculated during bootstrap.
    pub const fn initial_readiness(&self) -> MarketCatalogReadiness {
        self.initial_readiness
    }
}

impl Drop for MarketCatalogRuntime {
    fn drop(&mut self) {
        // Dropping the final sender lets the owner exit. Joining could block GPUI.
        self.worker.take();
    }
}

enum CatalogCommand {
    Snapshot {
        response: async_channel::Sender<MarketCatalogSnapshot>,
    },
    SubmitPage {
        partition_id: String,
        response:
            async_channel::Sender<Result<BybitInverseDiscoveryJob, MarketCatalogRuntimeError>>,
    },
    ApplyPage {
        fetched: BybitInverseFetchedPage,
        revision: RulesRevision,
        observed_at: MarketTimestamp,
        response: async_channel::Sender<Result<DiscoveryApplyOutcome, MarketCatalogRuntimeError>>,
    },
    FailPendingRequest {
        response: async_channel::Sender<Result<(), MarketCatalogRuntimeError>>,
    },
}

fn run_owner(
    mut reference_data: CanonicalReferenceData,
    mut discovery_service: Option<BybitInverseDiscoveryService>,
    canonical_data_ready: bool,
    receiver: mpsc::Receiver<CatalogCommand>,
) {
    while let Ok(command) = receiver.recv() {
        match command {
            CatalogCommand::Snapshot { response } => {
                let readiness = if !canonical_data_ready {
                    MarketCatalogReadiness::CanonicalReferenceDataIncomplete
                } else if discovery_service.is_none() {
                    MarketCatalogReadiness::ProviderNotConfigured
                } else {
                    MarketCatalogReadiness::Ready
                };
                let snapshot = MarketCatalogSnapshot {
                    catalog: Arc::new(reference_data.catalog().clone()),
                    schema_version: reference_data.schema_version(),
                    provenance_record_count: reference_data.provenance_record_count(),
                    readiness,
                };
                let _ = response.try_send(snapshot);
            }
            CatalogCommand::SubmitPage {
                partition_id,
                response,
            } => {
                let result = match (canonical_data_ready, discovery_service.as_mut()) {
                    (false, _) => Err(MarketCatalogRuntimeError::DiscoveryNotReady),
                    (true, Some(service)) => service
                        .submit_page(&partition_id)
                        .map_err(MarketCatalogRuntimeError::DiscoveryService),
                    (true, None) => Err(MarketCatalogRuntimeError::ProviderNotConfigured),
                };
                let _ = response.try_send(result);
            }
            CatalogCommand::ApplyPage {
                fetched,
                revision,
                observed_at,
                response,
            } => {
                let result = match (canonical_data_ready, discovery_service.as_mut()) {
                    (false, _) => Err(MarketCatalogRuntimeError::DiscoveryNotReady),
                    (true, Some(service)) => apply_fetched_page(
                        service,
                        &fetched,
                        reference_data.catalog_mut(),
                        revision,
                        observed_at,
                    )
                    .map_err(MarketCatalogRuntimeError::Application),
                    (true, None) => Err(MarketCatalogRuntimeError::ProviderNotConfigured),
                };
                let _ = response.try_send(result);
            }
            CatalogCommand::FailPendingRequest { response } => {
                let result = match discovery_service.as_mut() {
                    Some(service) => service
                        .fail_pending_request()
                        .map_err(MarketCatalogRuntimeError::DiscoveryService),
                    None => Err(MarketCatalogRuntimeError::ProviderNotConfigured),
                };
                let _ = response.try_send(result);
            }
        }
    }
}

/// Errors raised while starting or communicating with the catalog owner.
#[derive(Debug, Error)]
pub enum MarketCatalogRuntimeError {
    /// The finite command queue is full; no command was accepted.
    #[error("market catalog runtime command queue is full")]
    QueueFull,
    /// The owner thread has stopped.
    #[error("market catalog runtime worker has stopped")]
    WorkerStopped,
    /// Canonical reference data is incomplete, so discovery is disabled.
    #[error("market discovery is disabled because canonical reference data is incomplete")]
    DiscoveryNotReady,
    /// No provider discovery service has been configured.
    #[error("no provider discovery service is configured")]
    ProviderNotConfigured,
    /// The provider coordinator rejected the request transition.
    #[error(transparent)]
    DiscoveryService(#[from] BybitInverseDiscoveryServiceError),
    /// The transactional page-application boundary rejected the page.
    #[error(transparent)]
    Application(#[from] BybitInverseDiscoveryApplicationError),
}

/// The catalog owner could not start its dedicated thread.
#[derive(Debug, Error)]
pub enum MarketCatalogRuntimeStartError {
    /// The operating system could not create the owner thread.
    #[error("could not start market catalog owner thread: {0}")]
    ThreadSpawn(#[from] std::io::Error),
}

/// Starts a catalog owner from the embedded reviewed manifest.
pub fn start_embedded_market_catalog()
-> Result<MarketCatalogRuntime, EmbeddedMarketCatalogStartError> {
    let reference_data = super::load_embedded_manifest()?;
    Ok(MarketCatalogRuntime::start(reference_data, None)?)
}

/// Errors raised while bootstrapping the embedded market catalog.
#[derive(Debug, Error)]
pub enum EmbeddedMarketCatalogStartError {
    /// The embedded manifest is missing, malformed, or inconsistent.
    #[error(transparent)]
    ReferenceData(#[from] super::CanonicalReferenceDataError),
    /// The owner thread could not be created.
    #[error(transparent)]
    Runtime(#[from] MarketCatalogRuntimeStartError),
}

#[cfg(test)]
mod tests {
    use super::super::load_manifest;
    use super::*;

    fn empty_reference_data() -> CanonicalReferenceData {
        load_manifest(
            r#"{"schema_version":1,"assets":[],"exchange_asset_bindings":[],"instruments":[]}"#,
        )
        .unwrap()
    }

    #[test]
    fn empty_manifest_bootstraps_but_keeps_discovery_disabled() {
        let runtime = MarketCatalogRuntime::start(empty_reference_data(), None).unwrap();
        assert_eq!(
            runtime.initial_readiness(),
            MarketCatalogReadiness::CanonicalReferenceDataIncomplete
        );
    }

    #[test]
    fn runtime_snapshot_is_immutable_and_reports_empty_reference_data() {
        let runtime = MarketCatalogRuntime::start(empty_reference_data(), None).unwrap();
        let snapshot = block_on(runtime.handle().snapshot()).unwrap();
        assert_eq!(snapshot.catalog().asset_count(), 0);
        assert_eq!(snapshot.catalog().instrument_count(), 0);
        assert_eq!(snapshot.provenance_record_count(), 0);
        assert_eq!(
            snapshot.readiness(),
            MarketCatalogReadiness::CanonicalReferenceDataIncomplete
        );
    }

    #[test]
    fn empty_manifest_rejects_provider_page_submission() {
        let runtime = MarketCatalogRuntime::start(empty_reference_data(), None).unwrap();
        let result = block_on(runtime.handle().submit_bybit_inverse_page("linear"));
        assert!(matches!(
            result,
            Err(MarketCatalogRuntimeError::DiscoveryNotReady)
        ));
    }
    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        use std::{
            sync::Arc,
            task::{Context, Poll, Wake, Waker},
        };
        struct ThreadWake(thread::Thread);
        impl Wake for ThreadWake {
            fn wake(self: Arc<Self>) {
                self.0.unpark();
            }
            fn wake_by_ref(self: &Arc<Self>) {
                self.0.unpark();
            }
        }
        let waker = Waker::from(Arc::new(ThreadWake(thread::current())));
        let mut context = Context::from_waker(&waker);
        let mut future = Box::pin(future);
        loop {
            match future.as_mut().poll(&mut context) {
                Poll::Ready(output) => return output,
                Poll::Pending => thread::park(),
            }
        }
    }
}
