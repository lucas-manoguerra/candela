//! Public transport and response errors.

use candela_ingestion::providers::bybit::inverse_page::BybitInverseInstrumentsPageError;
use candela_ingestion::providers::bybit::inverse_query::BybitInverseInstrumentsPageQueryError;

/// Errors returned while fetching and validating a Bybit Inverse page.
#[derive(Debug, thiserror::Error)]
pub enum BybitRestError {
    /// The prepared request does not satisfy the Bybit Inverse query contract.
    #[error("invalid prepared Bybit Inverse request: {0}")]
    InvalidPreparedRequest(#[from] BybitInverseInstrumentsPageQueryError),
    /// The HTTP transport failed.
    #[error(transparent)]
    Transport(#[from] BybitRestTransportError),
    /// Bybit returned a non-success HTTP status.
    #[error("Bybit REST returned HTTP status {status}")]
    HttpStatus {
        /// Numeric HTTP status returned by the server.
        status: u16,
    },
    /// The response body could not be read or decoded.
    #[error(transparent)]
    Body(#[from] BybitRestBodyError),
    /// The body did not contain a page valid for the prepared request.
    #[error("Bybit Inverse page validation failed: {0}")]
    PageValidation(#[from] BybitInverseInstrumentsPageError),
}

/// Classified transport failure without leaking HTTP-client implementation types.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BybitRestTransportError {
    /// A configured network timeout expired.
    #[error("Bybit REST request timed out")]
    Timeout,
    /// DNS resolution or connection establishment failed.
    #[error("Bybit REST connection failed")]
    Connection,
    /// TLS negotiation or certificate validation failed.
    #[error("Bybit REST TLS negotiation failed")]
    Tls,
    /// An otherwise unclassified network/protocol failure occurred.
    #[error("Bybit REST transport failed")]
    Other,
}

/// Response body read/decoding failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BybitRestBodyError {
    /// The decoded body exceeded the configured byte limit.
    #[error("Bybit REST response body exceeded the configured size limit")]
    TooLarge,
    /// The response body could not be read.
    #[error("Bybit REST response body could not be read")]
    Read,
    /// The response body was not valid UTF-8.
    #[error("Bybit REST response body was not valid UTF-8")]
    InvalidUtf8,
}
