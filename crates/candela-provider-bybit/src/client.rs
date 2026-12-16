//! Blocking Bybit Inverse REST page client.

use std::sync::Arc;

use candela_ingestion::{
    MarketDiscoveryPreparedPageRequest,
    providers::bybit::{
        inverse_page::BybitInverseInstrumentsPage, inverse_query::BybitInverseInstrumentsPageQuery,
    },
};
use ureq::{Agent, Error as UreqError};

use crate::{BybitRestBodyError, BybitRestClientConfig, BybitRestError, BybitRestTransportError};

/// Reusable synchronous client for Bybit V5 Inverse instruments-info pages.
///
/// This client performs network I/O. Call it only from a bounded background worker,
/// never from the GPUI/UI thread. Fetching a page does not mutate ingestion state.
pub struct BybitInverseRestClient {
    agent: Agent,
    config: BybitRestClientConfig,
}

impl BybitInverseRestClient {
    /// Creates a client with a reusable connection pool and finite timeout budgets.
    pub fn new(config: BybitRestClientConfig) -> Self {
        let tls_config = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls_config)
            .timeout_global(Some(config.global_timeout()))
            .timeout_per_call(Some(config.global_timeout()))
            .timeout_connect(Some(config.connect_timeout()))
            .timeout_recv_body(Some(config.response_timeout()))
            .http_status_as_error(false)
            .https_only(false)
            .max_redirects(0)
            .build()
            .new_agent();
        Self { agent, config }
    }

    /// Fetches and validates exactly one prepared Inverse instruments-info page.
    ///
    /// The prepared request is borrowed immutably. The returned page is validated
    /// against that request, but coordinator advancement and catalog application
    /// remain explicit caller responsibilities.
    pub fn fetch_page(
        &self,
        prepared: &MarketDiscoveryPreparedPageRequest,
    ) -> Result<BybitInverseInstrumentsPage, BybitRestError> {
        let query = BybitInverseInstrumentsPageQuery::from_prepared(prepared)?;
        let endpoint = format!("{}{}", self.config.base_url(), query.endpoint_path());
        let parameters = query.query_parameters();

        let mut response = self
            .agent
            .get(&endpoint)
            .query_pairs(
                parameters
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str())),
            )
            .call()
            .map_err(map_transport_error)?;

        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(BybitRestError::HttpStatus { status });
        }

        let body = response
            .body_mut()
            .with_config()
            .limit(self.config.max_response_bytes())
            .read_to_string()
            .map_err(map_body_error)?;

        Ok(BybitInverseInstrumentsPage::parse(&body, prepared)?)
    }
}

fn map_transport_error(error: UreqError) -> BybitRestError {
    let category = match error {
        UreqError::Timeout(_) => BybitRestTransportError::Timeout,
        UreqError::Tls(_) | UreqError::Rustls(_) => BybitRestTransportError::Tls,
        UreqError::HostNotFound
        | UreqError::ConnectionFailed
        | UreqError::ConnectProxyFailed(_) => BybitRestTransportError::Connection,
        _ => BybitRestTransportError::Other,
    };
    BybitRestError::Transport(category)
}

fn map_body_error(error: UreqError) -> BybitRestError {
    let category = match error {
        UreqError::BodyExceedsLimit(_) => BybitRestBodyError::TooLarge,
        UreqError::Io(ref io_error) if io_error.kind() == std::io::ErrorKind::InvalidData => {
            BybitRestBodyError::InvalidUtf8
        }
        _ => BybitRestBodyError::Read,
    };
    BybitRestError::Body(category)
}
