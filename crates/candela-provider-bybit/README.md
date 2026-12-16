# candela-provider-bybit

This crate owns the blocking Bybit V5 public REST transport. Its first operation fetches one prepared Inverse instruments-info page and returns it only after the existing `candela-ingestion` validation contract succeeds.

## Execution boundary

`BybitInverseRestClient::fetch_page` performs synchronous network I/O. Dispatch it through a bounded background worker; never call it from the GPUI/UI thread. It does not mutate a snapshot coordinator, cursor, catalog, or application state. The caller explicitly records the validated page and applies any normalized discovery batch.

## Configuration and security

The default endpoint is `https://api.bybit.com`. Endpoint overrides are accepted only for HTTPS or loopback HTTP (`localhost`, `127.0.0.1`, `[::1]`) so local mock servers can exercise the production request path. Redirects are disabled to prevent endpoint downgrade or unexpected host changes. TLS certificate verification remains enabled.

Rustls certificate verification uses the operating-system trust store through `rustls-platform-verifier` where supported. Its Android backend includes the `webpki-root-certs` trust material (CDLA-Permissive-2.0), which must be kept current through routine dependency maintenance. The cryptographic provider is explicitly selected as Rustls with AWS-LC. Certificate verification is never disabled. Gzip and other unnecessary content features are disabled. Requests use finite global, connection, and response-body timeouts and enforce a decoded response-body size limit.

## Scope

The client intentionally does not implement retries, rate-limit scheduling, concurrency policy, authentication, WebSockets, historical backfill, other Bybit categories, catalog application, or snapshot orchestration. Those concerns require separate contracts and tests.
