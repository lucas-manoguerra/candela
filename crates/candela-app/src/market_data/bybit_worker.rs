//! Bounded application worker for synchronous Bybit REST requests.
//!
//! Submit from a GPUI event handler and await the returned job from a GPUI task.
//! The HTTP request itself runs only on the dedicated worker thread; never call
//! `fetch_page` directly from the UI thread or a GPUI executor future.

use std::{
    num::NonZeroUsize,
    sync::mpsc::{self, SyncSender, TrySendError},
    thread::{self, JoinHandle},
};

use candela_ingestion::MarketDiscoveryPreparedPageRequest;
use candela_ingestion::providers::bybit::inverse_page::BybitInverseInstrumentsPage;
use candela_provider_bybit::{BybitInverseRestClient, BybitRestError};
use thiserror::Error;

const WORKER_THREAD_NAME: &str = "candela-bybit-rest";
const MAX_QUEUE_CAPACITY: usize = 16;

/// A bounded, single-threaded executor for Bybit Inverse REST page requests.
///
/// At most one request is executing and `queue_capacity` additional requests can
/// wait. Submissions never wait for queue capacity. Dropping or shutting down the
/// worker closes submission and drains accepted jobs. Explicit shutdown joins the\n/// thread and must run away from the GPUI/UI thread; implicit drop detaches it so\n/// destroying an application entity never blocks the UI.
pub struct BybitRestWorker {
    sender: Option<SyncSender<FetchCommand>>,
    thread: Option<JoinHandle<()>>,
}

/// Completion handle for one accepted Bybit page request.
#[derive(Debug)]
pub struct BybitRestJob {
    receiver: async_channel::Receiver<Result<BybitInverseInstrumentsPage, BybitRestError>>,
}

impl BybitRestJob {
    /// Awaits the validated page without blocking a GPUI executor thread.
    pub async fn receive(self) -> Result<BybitInverseInstrumentsPage, BybitRestJobError> {
        match self.receiver.recv().await {
            Ok(Ok(page)) => Ok(page),
            Ok(Err(error)) => Err(BybitRestJobError::Fetch(error)),
            Err(_) => Err(BybitRestJobError::WorkerStopped),
        }
    }
}

impl BybitRestWorker {
    /// Starts one dedicated worker thread with a finite request queue.
    pub fn start(
        client: BybitInverseRestClient,
        queue_capacity: NonZeroUsize,
    ) -> Result<Self, BybitRestWorkerStartError> {
        if queue_capacity.get() > MAX_QUEUE_CAPACITY {
            return Err(BybitRestWorkerStartError::QueueCapacityTooLarge {
                requested: queue_capacity.get(),
                maximum: MAX_QUEUE_CAPACITY,
            });
        }
        let (sender, receiver) = mpsc::sync_channel(queue_capacity.get());
        let thread = thread::Builder::new()
            .name(WORKER_THREAD_NAME.to_owned())
            .spawn(move || run_worker(client, receiver))?;

        Ok(Self {
            sender: Some(sender),
            thread: Some(thread),
        })
    }

    /// Queues one prepared request without waiting for queue capacity.
    pub fn submit(
        &self,
        prepared: MarketDiscoveryPreparedPageRequest,
    ) -> Result<BybitRestJob, BybitRestSubmitError> {
        let sender = self
            .sender
            .as_ref()
            .ok_or(BybitRestSubmitError::WorkerStopped)?;
        let (response, receiver) = async_channel::bounded(1);
        let command = FetchCommand { prepared, response };

        match sender.try_send(command) {
            Ok(()) => Ok(BybitRestJob { receiver }),
            Err(TrySendError::Full(_)) => Err(BybitRestSubmitError::QueueFull),
            Err(TrySendError::Disconnected(_)) => Err(BybitRestSubmitError::WorkerStopped),
        }
    }

    /// Stops accepting work, drains accepted requests, and joins the worker thread.\n    ///\n    /// This method blocks until in-flight and queued requests finish (each transport\n    /// request has finite timeouts). Call it from a shutdown/background thread, never\n    /// from the GPUI/UI thread.
    pub fn shutdown(&mut self) -> Result<(), BybitRestWorkerShutdownError> {
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| BybitRestWorkerShutdownError::Panicked)?;
        }
        Ok(())
    }
}

impl Drop for BybitRestWorker {
    fn drop(&mut self) {
        // Closing the sender lets the worker drain accepted jobs and exit. Dropping
        // the JoinHandle detaches it; waiting here could freeze the GPUI/UI thread.
        self.sender.take();
        self.thread.take();
    }
}

struct FetchCommand {
    prepared: MarketDiscoveryPreparedPageRequest,
    response: async_channel::Sender<Result<BybitInverseInstrumentsPage, BybitRestError>>,
}

fn run_worker(client: BybitInverseRestClient, receiver: mpsc::Receiver<FetchCommand>) {
    while let Ok(command) = receiver.recv() {
        let result = client.fetch_page(&command.prepared);
        // A caller may abandon its completion handle. That must not terminate
        // the worker or prevent later queued requests from being processed.
        let _ = command.response.try_send(result);
    }
}

/// The worker could not be started with the requested configuration.
#[derive(Debug, Error)]
pub enum BybitRestWorkerStartError {
    /// The configured queue exceeds the application safety limit.
    #[error("Bybit REST worker queue capacity {requested} exceeds maximum {maximum}")]
    QueueCapacityTooLarge {
        /// Requested number of queued jobs.
        requested: usize,
        /// Maximum permitted number of queued jobs.
        maximum: usize,
    },
    /// The operating system could not create the worker thread.
    #[error("could not start the Bybit REST worker thread: {0}")]
    ThreadSpawn(#[from] std::io::Error),
}

/// A prepared request could not be accepted by the worker.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum BybitRestSubmitError {
    /// The bounded queue is full; the caller may retry after observing capacity.
    #[error("Bybit REST worker queue is full")]
    QueueFull,
    /// The worker is stopped or has terminated unexpectedly.
    #[error("Bybit REST worker is stopped")]
    WorkerStopped,
}

/// The worker did not deliver a completion result.
#[derive(Debug, Error)]
pub enum BybitRestJobError {
    /// The provider request failed.
    #[error(transparent)]
    Fetch(BybitRestError),
    /// The worker exited before delivering a result.
    #[error("Bybit REST worker stopped before delivering the result")]
    WorkerStopped,
}

/// The worker failed while shutting down.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum BybitRestWorkerShutdownError {
    /// The dedicated worker thread panicked.
    #[error("Bybit REST worker thread panicked")]
    Panicked,
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        num::NonZeroUsize,
        sync::mpsc::{self, Receiver, Sender},
        thread,
        time::Duration,
    };

    use candela_domain::market::Exchange;
    use candela_ingestion::{
        MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope, MarketDiscoveryMarketFamily,
        MarketDiscoveryQueryParameter, MarketDiscoveryScope,
    };
    use candela_provider_bybit::{BybitInverseRestClient, BybitRestClientConfig};

    use super::{BybitRestSubmitError, BybitRestWorker};

    const VALID_EMPTY_PAGE: &str = r#"{"retCode":0,"retMsg":"OK","result":{"category":"inverse","nextPageCursor":"","list":[]}}"#;

    struct MockServer {
        base_url: String,
        first_request: Receiver<()>,
        release_first: Sender<()>,
        thread: thread::JoinHandle<()>,
    }

    fn spawn_mock_server(request_count: usize, gate_first: bool) -> MockServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (accepted_sender, first_request) = mpsc::channel();
        let (release_first, release_receiver) = mpsc::channel();
        let thread = thread::spawn(move || {
            for index in 0..request_count {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut request = Vec::new();
                let mut buffer = [0_u8; 1024];
                loop {
                    let count = stream.read(&mut buffer).unwrap();
                    if count == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..count]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                }
                if index == 0 {
                    let _ = accepted_sender.send(());
                    if gate_first {
                        release_receiver
                            .recv_timeout(Duration::from_secs(3))
                            .unwrap();
                    }
                }
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    VALID_EMPTY_PAGE.len(),
                    VALID_EMPTY_PAGE
                );
                stream.write_all(response.as_bytes()).unwrap();
            }
        });

        MockServer {
            base_url: format!("http://{address}"),
            first_request,
            release_first,
            thread,
        }
    }

    fn prepared_request() -> candela_ingestion::MarketDiscoveryPreparedPageRequest {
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
        let descriptor = candela_ingestion::MarketDiscoveryQueryDescriptor::new(
            "bybit:v5:market:instruments-info:inverse",
            effective,
        )
        .unwrap();
        let execution = candela_ingestion::MarketDiscoveryPartitionExecution::new(
            candela_ingestion::MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
        );
        execution.prepare_page_request(descriptor).unwrap()
    }

    fn client(base_url: String) -> BybitInverseRestClient {
        let config = BybitRestClientConfig::default()
            .with_base_url(base_url)
            .unwrap();
        BybitInverseRestClient::new(config)
    }

    #[test]
    fn dispatches_fetch_on_worker_and_delivers_validated_page() {
        let coordinator =
            candela_ingestion::providers::bybit::inverse_snapshot::snapshot_coordinator().unwrap();
        let prepared = coordinator.prepare_page_request("status:Trading").unwrap();
        let server = spawn_mock_server(1, false);
        let mut worker = BybitRestWorker::start(
            client(server.base_url.clone()),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();

        let job = worker.submit(prepared).unwrap();
        let result = job.receiver.recv_blocking().unwrap().unwrap();
        assert!(result.instruments().is_empty());
        assert_eq!(
            coordinator
                .partition("status:Trading")
                .unwrap()
                .expected_cursor(),
            None
        );
        server.thread.join().unwrap();
        worker.shutdown().unwrap();
    }

    #[test]
    fn rejects_submissions_when_the_bounded_queue_is_full() {
        let server = spawn_mock_server(2, true);
        let mut worker = BybitRestWorker::start(
            client(server.base_url.clone()),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();

        let first = worker.submit(prepared_request()).unwrap();
        server
            .first_request
            .recv_timeout(Duration::from_secs(2))
            .unwrap();
        let second = worker.submit(prepared_request()).unwrap();
        assert_eq!(
            worker.submit(prepared_request()).unwrap_err(),
            BybitRestSubmitError::QueueFull
        );

        server.release_first.send(()).unwrap();
        worker.shutdown().unwrap();
        assert!(first.receiver.recv_blocking().unwrap().is_ok());
        assert!(second.receiver.recv_blocking().unwrap().is_ok());
        server.thread.join().unwrap();
    }

    #[test]
    fn dropped_completion_does_not_stop_later_requests() {
        let server = spawn_mock_server(2, false);
        let mut worker = BybitRestWorker::start(
            client(server.base_url.clone()),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();

        drop(worker.submit(prepared_request()).unwrap());
        server
            .first_request
            .recv_timeout(Duration::from_secs(2))
            .unwrap();
        let second = worker.submit(prepared_request()).unwrap();
        assert!(second.receiver.recv_blocking().unwrap().is_ok());

        server.thread.join().unwrap();
        worker.shutdown().unwrap();
    }

    #[test]
    fn dropping_worker_does_not_wait_for_in_flight_network_io() {
        let server = spawn_mock_server(1, true);
        let worker = BybitRestWorker::start(
            client(server.base_url.clone()),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        let job = worker.submit(prepared_request()).unwrap();
        server
            .first_request
            .recv_timeout(Duration::from_secs(2))
            .unwrap();

        drop(worker);
        server.release_first.send(()).unwrap();
        assert!(job.receiver.recv_blocking().unwrap().is_ok());
        server.thread.join().unwrap();
    }

    #[test]
    fn rejects_excessive_queue_capacity_before_starting_a_thread() {
        assert!(matches!(
            BybitRestWorker::start(
                BybitInverseRestClient::new(BybitRestClientConfig::default()),
                NonZeroUsize::new(17).unwrap(),
            ),
            Err(super::BybitRestWorkerStartError::QueueCapacityTooLarge {
                requested: 17,
                maximum: 16
            })
        ));
    }

    #[test]
    fn shutdown_closes_submission_and_joins_worker() {
        let server = spawn_mock_server(0, false);
        let mut worker = BybitRestWorker::start(
            client(server.base_url.clone()),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        worker.shutdown().unwrap();
        assert_eq!(
            worker.submit(prepared_request()).unwrap_err(),
            BybitRestSubmitError::WorkerStopped
        );
        server.thread.join().unwrap();
    }
}
