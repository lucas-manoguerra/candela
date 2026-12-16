use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Mutex,
    thread,
    time::Duration,
};

use candela_domain::market::Exchange;
use candela_ingestion::{
    MarketDiscoveryCoverage, MarketDiscoveryEffectiveQueryScope, MarketDiscoveryMarketFamily,
    MarketDiscoveryPartition, MarketDiscoveryPartitionExecution,
    MarketDiscoveryPreparedPageRequest, MarketDiscoveryQueryDescriptor,
    MarketDiscoveryQueryParameter, MarketDiscoveryScope,
};
use candela_provider_bybit::{
    BybitInverseRestClient, BybitRestBodyError, BybitRestClientConfig, BybitRestError,
    BybitRestTransportError,
};

static TEST_LOCK: Mutex<()> = Mutex::new(());

const VALID_EMPTY_PAGE: &str =
    r#"{"retCode":0,"retMsg":"OK","result":{"category":"inverse","nextPageCursor":"","list":[]}}"#;

fn prepared_request(
    cursor: Option<&str>,
) -> (
    MarketDiscoveryPartitionExecution,
    MarketDiscoveryPreparedPageRequest,
) {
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
        MarketDiscoveryQueryDescriptor::new("bybit:v5:market:instruments-info:inverse", effective)
            .unwrap();
    let mut execution = MarketDiscoveryPartitionExecution::new(
        MarketDiscoveryPartition::new("status:Trading", true).unwrap(),
    );
    if let Some(cursor) = cursor {
        execution.record_page(None, Some(cursor)).unwrap();
    }
    let request = execution.prepare_page_request(descriptor).unwrap();
    (execution, request)
}

fn mock_server(
    status: u16,
    body: impl Into<String>,
    delay: Duration,
) -> (String, thread::JoinHandle<String>) {
    let body = body.into();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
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
        let request_line = String::from_utf8_lossy(&request)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned();
        thread::sleep(delay);
        let reason = if status == 200 {
            "OK"
        } else {
            "Service Unavailable"
        };
        let response = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        request_line
    });
    (format!("http://{address}"), handle)
}

fn client(base_url: String) -> BybitInverseRestClient {
    let config = BybitRestClientConfig::default()
        .with_base_url(base_url)
        .unwrap();
    BybitInverseRestClient::new(config)
}

#[test]
fn sends_typed_query_and_encodes_opaque_cursor_exactly_once() {
    let _guard = TEST_LOCK.lock().unwrap();
    let cursor = "first%3DBTCUSD%26last%3DETHUSD";
    let (execution, request) = prepared_request(Some(cursor));
    let (base_url, server) = mock_server(200, VALID_EMPTY_PAGE, Duration::ZERO);

    let page = client(base_url).fetch_page(&request).unwrap();
    let request_line = server.join().unwrap();

    assert!(request_line.starts_with("GET /v5/market/instruments-info?"));
    assert!(request_line.contains("category=inverse"));
    assert!(request_line.contains("limit=1000"));
    assert!(request_line.contains("status=Trading"));
    assert!(request_line.contains("cursor=first%253DBTCUSD%2526last%253DETHUSD"));
    assert_eq!(page.instruments().len(), 0);
    assert_eq!(execution.expected_cursor(), Some(cursor));
}

#[test]
fn returns_a_validated_page_without_advancing_execution_state() {
    let _guard = TEST_LOCK.lock().unwrap();
    let (execution, request) = prepared_request(None);
    let original_request = request.clone();
    let (base_url, server) = mock_server(200, VALID_EMPTY_PAGE, Duration::ZERO);

    client(base_url).fetch_page(&request).unwrap();
    server.join().unwrap();

    assert_eq!(request, original_request);
    assert_eq!(execution.expected_cursor(), None);
}

#[test]
fn fetching_does_not_advance_snapshot_coordinator() {
    let _guard = TEST_LOCK.lock().unwrap();
    let coordinator =
        candela_ingestion::providers::bybit::inverse_snapshot::snapshot_coordinator().unwrap();
    let request = coordinator.prepare_page_request("status:Trading").unwrap();
    let (base_url, server) = mock_server(200, VALID_EMPTY_PAGE, Duration::ZERO);

    client(base_url).fetch_page(&request).unwrap();
    server.join().unwrap();

    assert_eq!(
        coordinator
            .partition("status:Trading")
            .unwrap()
            .expected_cursor(),
        None
    );
}
#[test]
fn classifies_non_success_http_status() {
    let _guard = TEST_LOCK.lock().unwrap();
    let (_, request) = prepared_request(None);
    let (base_url, server) = mock_server(503, "unavailable", Duration::ZERO);

    let error = client(base_url).fetch_page(&request).unwrap_err();
    server.join().unwrap();
    assert!(matches!(error, BybitRestError::HttpStatus { status: 503 }));
}

#[test]
fn rejects_malformed_json_and_provider_api_errors() {
    let _guard = TEST_LOCK.lock().unwrap();
    let (_, request) = prepared_request(None);
    let (base_url, server) = mock_server(200, "{not-json", Duration::ZERO);
    assert!(matches!(
        client(base_url).fetch_page(&request),
        Err(BybitRestError::PageValidation(_))
    ));
    server.join().unwrap();

    let (base_url, server) = mock_server(
        200,
        r#"{"retCode":10001,"retMsg":"Invalid request"}"#,
        Duration::ZERO,
    );
    assert!(matches!(
        client(base_url).fetch_page(&request),
        Err(BybitRestError::PageValidation(_))
    ));
    server.join().unwrap();
}

#[test]
fn rejects_response_lifecycle_mismatch() {
    let _guard = TEST_LOCK.lock().unwrap();
    let (_, request) = prepared_request(None);
    let body = r#"{"retCode":0,"retMsg":"OK","result":{"category":"inverse","nextPageCursor":"","list":[{"symbol":"BTCUSD","baseCoin":"BTC","quoteCoin":"USD","contractType":"InversePerpetual","status":"PendingOpen"}]}}"#;
    let (base_url, server) = mock_server(200, body, Duration::ZERO);

    assert!(matches!(
        client(base_url).fetch_page(&request),
        Err(BybitRestError::PageValidation(_))
    ));
    server.join().unwrap();
}

#[test]
fn enforces_response_body_limit() {
    let _guard = TEST_LOCK.lock().unwrap();
    let (_, request) = prepared_request(None);
    let body = "x".repeat(128);
    let (base_url, server) = mock_server(200, body, Duration::ZERO);
    let config = BybitRestClientConfig::default()
        .with_base_url(base_url)
        .unwrap()
        .with_max_response_bytes(32)
        .unwrap();

    assert!(matches!(
        BybitInverseRestClient::new(config).fetch_page(&request),
        Err(BybitRestError::Body(BybitRestBodyError::TooLarge))
    ));
    server.join().unwrap();
}

#[test]
fn classifies_response_timeout() {
    let _guard = TEST_LOCK.lock().unwrap();
    let (_, request) = prepared_request(None);
    let (base_url, server) = mock_server(200, VALID_EMPTY_PAGE, Duration::from_millis(200));
    let config = BybitRestClientConfig::default()
        .with_base_url(base_url)
        .unwrap()
        .with_timeouts(
            Duration::from_millis(80),
            Duration::from_secs(1),
            Duration::from_millis(80),
        )
        .unwrap();

    let error = BybitInverseRestClient::new(config)
        .fetch_page(&request)
        .unwrap_err();
    assert!(matches!(
        error,
        BybitRestError::Transport(BybitRestTransportError::Timeout)
    ));
    let _ = server.join();
}

#[test]
fn rejects_insecure_non_loopback_endpoint_configuration() {
    assert!(
        BybitRestClientConfig::default()
            .with_base_url("http://example.com")
            .is_err()
    );
    assert!(
        BybitRestClientConfig::default()
            .with_base_url("https://example.com/v5")
            .is_err()
    );
}
