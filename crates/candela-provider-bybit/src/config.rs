//! Configuration for the Bybit REST client.

use std::time::Duration;

use ureq::http::Uri;

/// Default public Bybit V5 REST base URL.
pub const BYBIT_PUBLIC_REST_BASE_URL: &str = "https://api.bybit.com";

/// Configuration for a reusable Bybit REST client.
#[derive(Clone, Debug)]
pub struct BybitRestClientConfig {
    base_url: String,
    global_timeout: Duration,
    connect_timeout: Duration,
    response_timeout: Duration,
    max_response_bytes: u64,
}

impl Default for BybitRestClientConfig {
    fn default() -> Self {
        Self {
            base_url: BYBIT_PUBLIC_REST_BASE_URL.to_owned(),
            global_timeout: Duration::from_secs(15),
            connect_timeout: Duration::from_secs(5),
            response_timeout: Duration::from_secs(10),
            max_response_bytes: 2 * 1024 * 1024,
        }
    }
}

impl BybitRestClientConfig {
    /// Overrides the base URL, primarily for local deterministic mock-server tests.
    ///
    /// HTTPS is required except for loopback HTTP endpoints (`localhost`, `127.0.0.1`,
    /// and `[::1]`). The URL must not include a path, query, or fragment.
    pub fn with_base_url(
        mut self,
        base_url: impl Into<String>,
    ) -> Result<Self, BybitRestClientConfigError> {
        let base_url = base_url.into();
        validate_base_url(&base_url)?;
        self.base_url = base_url.trim_end_matches('/').to_owned();
        Ok(self)
    }

    /// Sets finite global, connection, and response-body timeout budgets.
    pub fn with_timeouts(
        mut self,
        global: Duration,
        connect: Duration,
        response: Duration,
    ) -> Result<Self, BybitRestClientConfigError> {
        if global.is_zero() || connect.is_zero() || response.is_zero() {
            return Err(BybitRestClientConfigError::ZeroTimeout);
        }
        self.global_timeout = global;
        self.connect_timeout = connect;
        self.response_timeout = response;
        Ok(self)
    }

    /// Sets the maximum decoded response-body size in bytes.
    pub fn with_max_response_bytes(
        mut self,
        max_response_bytes: u64,
    ) -> Result<Self, BybitRestClientConfigError> {
        if max_response_bytes == 0 {
            return Err(BybitRestClientConfigError::ZeroResponseLimit);
        }
        self.max_response_bytes = max_response_bytes;
        Ok(self)
    }

    pub(crate) fn base_url(&self) -> &str {
        &self.base_url
    }

    pub(crate) const fn global_timeout(&self) -> Duration {
        self.global_timeout
    }

    pub(crate) const fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    pub(crate) const fn response_timeout(&self) -> Duration {
        self.response_timeout
    }

    pub(crate) const fn max_response_bytes(&self) -> u64 {
        self.max_response_bytes
    }
}

fn validate_base_url(base_url: &str) -> Result<(), BybitRestClientConfigError> {
    let uri = base_url
        .parse::<Uri>()
        .map_err(|_| BybitRestClientConfigError::InvalidBaseUrl)?;
    let scheme = uri
        .scheme_str()
        .ok_or(BybitRestClientConfigError::InvalidBaseUrl)?;
    let host = uri
        .host()
        .ok_or(BybitRestClientConfigError::InvalidBaseUrl)?;

    let is_loopback_http =
        scheme == "http" && matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1");
    if scheme != "https" && !is_loopback_http {
        return Err(BybitRestClientConfigError::InsecureBaseUrl);
    }
    if uri.path() != "/"
        || uri.query().is_some()
        || uri
            .authority()
            .is_some_and(|authority| authority.as_str().contains('@'))
    {
        return Err(BybitRestClientConfigError::InvalidBaseUrl);
    }
    Ok(())
}

/// A Bybit REST client configuration is invalid.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BybitRestClientConfigError {
    /// The base URL is malformed or contains a path/query/fragment.
    #[error("Bybit REST base URL must be an origin without a path or query")]
    InvalidBaseUrl,
    /// Non-HTTPS URLs are permitted only for loopback mock servers.
    #[error("Bybit REST base URL must use HTTPS outside loopback mock servers")]
    InsecureBaseUrl,
    /// Timeout budgets must be non-zero.
    #[error("Bybit REST timeout budgets must be non-zero")]
    ZeroTimeout,
    /// The response size limit must be non-zero.
    #[error("Bybit REST response size limit must be non-zero")]
    ZeroResponseLimit,
}
