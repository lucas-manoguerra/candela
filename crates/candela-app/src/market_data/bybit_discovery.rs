//! Application-owned orchestration for Bybit Inverse market discovery.
//!
//! This module composes provider-neutral snapshot state with the bounded provider
//! worker. Catalog conversion and application remain caller-owned operations.

use std::num::NonZeroUsize;

use candela_ingestion::{
    MarketDiscoveryPartitionExecutionStatus, MarketDiscoverySnapshotAssessment,
    MarketDiscoverySnapshotCoordinator, MarketDiscoverySnapshotCoordinatorError,
    providers::bybit::{
        inverse_page::{BybitInverseInstrumentsPage, BybitInverseInstrumentsPageError},
        inverse_snapshot::{self, BybitInverseSnapshotCoordinatorError},
    },
};
use candela_provider_bybit::BybitInverseRestClient;
use thiserror::Error;

use super::bybit_worker::{
    BybitRestJobError, BybitRestSubmitError, BybitRestWorker, BybitRestWorkerShutdownError,
    BybitRestWorkerStartError,
};

/// Coordinates one Bybit Inverse snapshot while keeping transport and catalog work separate.
///
/// Submitting a page does not advance the snapshot. The service allows only one
/// outstanding request at a time; after the caller awaits its job and successfully
/// applies the page's discovery batch, it must pass the fetched page to
/// [`Self::record_applied_page`]. A failed or abandoned request must be resolved with
/// [`Self::fail_pending_request`] before another request can be submitted.
///
/// Network I/O always runs on the dedicated worker thread. This service has no GPUI
/// dependency and does not own or mutate a market catalog.
pub struct BybitInverseDiscoveryService {
    worker: BybitRestWorker,
    coordinator: MarketDiscoverySnapshotCoordinator,
    pending_partition: Option<String>,
}

/// Awaitable completion for one submitted Bybit Inverse partition page.
pub struct BybitInverseDiscoveryJob {
    partition_id: String,
    job: super::bybit_worker::BybitRestJob,
}

impl BybitInverseDiscoveryJob {
    /// Awaits the worker and returns the validated page with its partition identity.
    pub async fn receive(self) -> Result<BybitInverseFetchedPage, BybitRestJobError> {
        let page = self.job.receive().await?;
        Ok(BybitInverseFetchedPage {
            partition_id: self.partition_id,
            page,
        })
    }
}

/// A validated page returned by a specific discovery-service request.
pub struct BybitInverseFetchedPage {
    partition_id: String,
    page: BybitInverseInstrumentsPage,
}

impl BybitInverseFetchedPage {
    /// Returns the validated page for conversion into a discovery batch.
    pub fn page(&self) -> &BybitInverseInstrumentsPage {
        &self.page
    }

    /// Returns the declared partition that produced this page.
    pub fn partition_id(&self) -> &str {
        &self.partition_id
    }
}

impl BybitInverseDiscoveryService {
    /// Starts the bounded REST worker and creates a canonical Inverse snapshot coordinator.
    pub fn start(
        client: BybitInverseRestClient,
        queue_capacity: NonZeroUsize,
    ) -> Result<Self, BybitInverseDiscoveryServiceStartError> {
        let coordinator = inverse_snapshot::snapshot_coordinator()?;
        let worker = BybitRestWorker::start(client, queue_capacity)?;

        Ok(Self {
            worker,
            coordinator,
            pending_partition: None,
        })
    }

    /// Submits the next page for one declared partition without blocking.
    ///
    /// The returned job is awaitable. The service records the outstanding partition
    /// before returning, so dropping or cancelling the job cannot make the same cursor
    /// available for duplicate submission. Resolve it with `record_applied_page` after
    /// successful catalog application, or `fail_pending_request` on terminal failure.
    pub fn submit_page(
        &mut self,
        partition_id: &str,
    ) -> Result<BybitInverseDiscoveryJob, BybitInverseDiscoveryServiceError> {
        if self.pending_partition.is_some() {
            return Err(BybitInverseDiscoveryServiceError::PendingRequest);
        }

        let request = self.coordinator.prepare_page_request(partition_id)?;
        let job = self.worker.submit(request)?;
        self.pending_partition = Some(partition_id.to_owned());

        Ok(BybitInverseDiscoveryJob {
            partition_id: partition_id.to_owned(),
            job,
        })
    }

    /// Records a fetched page after the caller successfully applies its discovery batch.
    ///
    /// The fetched-page token must belong to the outstanding request. This method
    /// advances only the snapshot coordinator; it deliberately does not receive or
    /// mutate the catalog. Callers must apply the complete batch first.
    pub fn record_applied_page(
        &mut self,
        fetched: &BybitInverseFetchedPage,
    ) -> Result<(), BybitInverseDiscoveryServiceError> {
        let expected_partition = self
            .pending_partition
            .as_deref()
            .ok_or(BybitInverseDiscoveryServiceError::NoPendingRequest)?;
        if expected_partition != fetched.partition_id {
            return Err(BybitInverseDiscoveryServiceError::UnexpectedPagePartition {
                expected: expected_partition.to_owned(),
                actual: fetched.partition_id.clone(),
            });
        }

        fetched.page.record_in_coordinator(&mut self.coordinator)?;
        self.pending_partition.take();
        Ok(())
    }

    /// Marks the outstanding partition as failed after a terminal request, mapping,
    /// or catalog-application failure. Also resolves an abandoned/cancelled job.
    pub fn fail_pending_request(&mut self) -> Result<(), BybitInverseDiscoveryServiceError> {
        let partition_id = self
            .pending_partition
            .as_deref()
            .ok_or(BybitInverseDiscoveryServiceError::NoPendingRequest)?;
        self.coordinator.mark_failed(partition_id)?;
        self.pending_partition.take();
        Ok(())
    }

    /// Marks a partition as failed when no request is outstanding.
    pub fn mark_partition_failed(
        &mut self,
        partition_id: &str,
    ) -> Result<(), BybitInverseDiscoveryServiceError> {
        if self.pending_partition.is_some() {
            return Err(BybitInverseDiscoveryServiceError::PendingRequest);
        }
        self.coordinator.mark_failed(partition_id)?;
        Ok(())
    }

    /// Returns the current execution state for a declared partition.
    pub fn partition_status(
        &self,
        partition_id: &str,
    ) -> Option<MarketDiscoveryPartitionExecutionStatus> {
        self.coordinator
            .partition(partition_id)
            .map(|partition| partition.status())
    }

    /// Returns the exact next opaque cursor for a partition, if one has been recorded.
    pub fn expected_cursor(&self, partition_id: &str) -> Option<&str> {
        self.coordinator
            .partition(partition_id)
            .and_then(|partition| partition.expected_cursor())
    }

    /// Returns the aggregate traversal, lifecycle-coverage, and consistency assessment.
    pub fn assess_snapshot(&self) -> MarketDiscoverySnapshotAssessment {
        self.coordinator.assess_snapshot()
    }

    /// Stops accepting work and joins the worker thread.
    ///
    /// This is blocking and must be called from an application shutdown/background
    /// thread, never from the GPUI/UI thread. Dropping the service remains non-blocking.
    pub fn shutdown(&mut self) -> Result<(), BybitRestWorkerShutdownError> {
        self.worker.shutdown()
    }
}

/// The Bybit Inverse discovery service could not be initialized.
#[derive(Debug, Error)]
pub enum BybitInverseDiscoveryServiceStartError {
    /// The canonical snapshot coordinator could not be constructed.
    #[error(transparent)]
    Coordinator(#[from] BybitInverseSnapshotCoordinatorError),
    /// The bounded REST worker could not be started.
    #[error(transparent)]
    Worker(#[from] BybitRestWorkerStartError),
}

/// An operation on the Bybit Inverse discovery service was rejected.
#[derive(Debug, Error)]
pub enum BybitInverseDiscoveryServiceError {
    /// An earlier request must be recorded or failed before another is submitted.
    #[error("a Bybit Inverse request is still pending resolution")]
    PendingRequest,
    /// No request is currently awaiting resolution.
    #[error("no Bybit Inverse request is pending")]
    NoPendingRequest,
    /// The fetched page does not belong to the outstanding request.
    #[error(
        "fetched Bybit Inverse page partition mismatch: expected {expected}, received {actual}"
    )]
    UnexpectedPagePartition { expected: String, actual: String },
    /// The snapshot coordinator rejected the requested transition.
    #[error(transparent)]
    Coordinator(#[from] MarketDiscoverySnapshotCoordinatorError),
    /// The bounded worker did not accept the request.
    #[error(transparent)]
    Submit(#[from] BybitRestSubmitError),
    /// The validated page could not advance the snapshot coordinator.
    #[error(transparent)]
    Page(#[from] BybitInverseInstrumentsPageError),
}
#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        num::NonZeroUsize,
        sync::Arc,
        task::{Context, Poll, Wake, Waker},
        thread,
        time::Duration,
    };

    use candela_domain::{
        instrument::{MarketCatalog, RulesRevision},
        market_data::MarketTimestamp,
    };
    use candela_provider_bybit::{BybitInverseRestClient, BybitRestClientConfig};

    use super::*;

    struct ThreadWake(thread::Thread);

    impl Wake for ThreadWake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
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

    fn response(next_cursor: &str) -> String {
        format!(
            r#"{{"retCode":0,"retMsg":"OK","result":{{"category":"inverse","list":[],"nextPageCursor":"{next_cursor}"}}}}"#
        )
    }

    fn mock_server(responses: Vec<String>) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for body in responses {
                let (mut stream, _) = listener.accept().unwrap();
                serve_response(&mut stream, &body);
            }
        });
        (format!("http://{address}"), server)
    }

    fn serve_response(stream: &mut TcpStream, body: &str) {
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = [0_u8; 4096];
        let _ = stream.read(&mut request).unwrap();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
        stream.flush().unwrap();
    }

    fn service(base_url: &str) -> BybitInverseDiscoveryService {
        let config = BybitRestClientConfig::default()
            .with_base_url(base_url)
            .unwrap();
        BybitInverseDiscoveryService::start(
            BybitInverseRestClient::new(config),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap()
    }

    fn apply_empty_page_batch(page: &BybitInverseInstrumentsPage) {
        let batch = page
            .to_discovery_batch(
                &MarketCatalog::new(),
                RulesRevision::new(1).unwrap(),
                MarketTimestamp::from_unix_nanoseconds(1).unwrap(),
            )
            .unwrap();
        let mut catalog = MarketCatalog::new();
        batch.apply(&mut catalog).unwrap();
    }

    #[test]
    fn serializes_pages_and_advances_cursor_only_after_explicit_recording() {
        let (base_url, server) = mock_server(vec![response("opaque+cursor/%2F"), response("")]);
        let mut service = service(&base_url);

        let first_job = service.submit_page("status:Trading").unwrap();
        assert!(matches!(
            service.submit_page("status:Trading"),
            Err(BybitInverseDiscoveryServiceError::PendingRequest)
        ));
        let first_page = block_on(first_job.receive()).unwrap();
        assert_eq!(
            first_page.page().next_page_cursor(),
            Some("opaque+cursor/%2F")
        );
        assert_eq!(first_page.partition_id(), "status:Trading");
        assert_eq!(service.expected_cursor("status:Trading"), None);
        assert_eq!(
            service.partition_status("status:Trading"),
            Some(MarketDiscoveryPartitionExecutionStatus::Pending)
        );
        apply_empty_page_batch(first_page.page());
        service.record_applied_page(&first_page).unwrap();
        assert_eq!(
            service.expected_cursor("status:Trading"),
            Some("opaque+cursor/%2F")
        );

        let terminal_job = service.submit_page("status:Trading").unwrap();
        let terminal_page = block_on(terminal_job.receive()).unwrap();
        assert_eq!(terminal_page.page().next_page_cursor(), None);
        apply_empty_page_batch(terminal_page.page());
        service.record_applied_page(&terminal_page).unwrap();
        assert_eq!(
            service.partition_status("status:Trading"),
            Some(MarketDiscoveryPartitionExecutionStatus::Complete)
        );

        service.shutdown().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn abandoning_a_pending_job_requires_explicit_failure_resolution() {
        let (base_url, server) = mock_server(vec![response("")]);
        let mut service = service(&base_url);

        let job = service.submit_page("status:Trading").unwrap();
        drop(job);
        assert!(matches!(
            service.submit_page("status:Trading"),
            Err(BybitInverseDiscoveryServiceError::PendingRequest)
        ));
        service.fail_pending_request().unwrap();
        assert_eq!(
            service.partition_status("status:Trading"),
            Some(MarketDiscoveryPartitionExecutionStatus::Failed)
        );

        service.shutdown().unwrap();
        server.join().unwrap();
    }
}
