//! Transactional application of validated Bybit Inverse discovery pages.
//!
//! This module composes the provider-neutral discovery batch with the application
//! snapshot coordinator while leaving canonical identity ownership with the caller.

use candela_domain::{
    instrument::{MarketCatalog, RulesRevision},
    market_data::MarketTimestamp,
};
use candela_ingestion::{
    DiscoveryApplyError, DiscoveryApplyOutcome,
    providers::bybit::inverse_page::BybitInverseInstrumentsPageDiscoveryError,
};
use thiserror::Error;

use super::bybit_discovery::{
    BybitInverseDiscoveryService, BybitInverseDiscoveryServiceError, BybitInverseFetchedPage,
};

/// Converts and applies one fetched page, then advances its discovery cursor.
///
/// Catalog changes are staged against a candidate clone. The candidate is committed
/// only after the complete discovery batch applies and the service accepts the page
/// against its outstanding prepared request. Any error leaves the caller's catalog
/// and the coordinator cursor unchanged; the pending request remains available for
/// explicit resolution through `fail_pending_request`.
///
/// The caller must provide all canonical asset bindings and derivative identities.
/// This operation never infers canonical identity from provider tickers or symbols.
pub fn apply_fetched_page(
    service: &mut BybitInverseDiscoveryService,
    fetched: &BybitInverseFetchedPage,
    catalog: &mut MarketCatalog,
    revision: RulesRevision,
    observed_at: MarketTimestamp,
) -> Result<DiscoveryApplyOutcome, BybitInverseDiscoveryApplicationError> {
    let mut candidate = catalog.clone();
    let batch = fetched
        .page()
        .to_discovery_batch(&candidate, revision, observed_at)?;
    let outcome = batch.apply(&mut candidate)?;

    service.record_applied_page(fetched)?;
    *catalog = candidate;

    Ok(outcome)
}

/// A validated Bybit Inverse page could not be committed to the application catalog.
#[derive(Debug, Error)]
pub enum BybitInverseDiscoveryApplicationError {
    /// A provider instrument could not be mapped using the supplied canonical catalog.
    #[error(transparent)]
    Mapping(#[from] BybitInverseInstrumentsPageDiscoveryError),
    /// The complete discovery batch conflicted with the candidate catalog.
    #[error(transparent)]
    Apply(#[from] DiscoveryApplyError),
    /// The discovery service rejected the corresponding cursor transition.
    #[error(transparent)]
    Service(#[from] BybitInverseDiscoveryServiceError),
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        io::{Read, Write},
        net::TcpListener,
        num::NonZeroUsize,
        sync::Arc,
        task::{Context, Poll, Wake, Waker},
        thread,
        time::Duration,
    };

    use candela_domain::{
        instrument::{
            Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, CanonicalInstrument,
            ExchangeAssetReference, InstrumentId, InstrumentListing, MarketCatalog, RulesRevision,
        },
        market::{AssetCode, ContractKind, DerivativeMarket, Exchange, MarginModel, MarketProduct},
        market_data::{MarketTimestamp, Volume},
    };
    use candela_provider_bybit::{BybitInverseRestClient, BybitRestClientConfig};

    use super::*;
    use crate::market_data::{
        bybit_discovery::BybitInverseDiscoveryService, reference_data::load_embedded_manifest,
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

    fn response() -> String {
        r#"{"retCode":0,"retMsg":"OK","result":{"category":"inverse","nextPageCursor":"cursor-next","list":[{"symbol":"BTCUSD","baseCoin":"BTC","quoteCoin":"USD","settleCoin":"BTC","contractType":"InversePerpetual","status":"Trading","priceFilter":{"tickSize":"0.5"},"lotSizeFilter":{"minOrderQty":"1","qtyStep":"1"}}]}}"#.to_owned()
    }

    fn response_with_btc_and_eth() -> String {
        r#"{"retCode":0,"retMsg":"OK","result":{"category":"inverse","nextPageCursor":"cursor-next","list":[{"symbol":"BTCUSD","baseCoin":"BTC","quoteCoin":"USD","settleCoin":"BTC","contractType":"InversePerpetual","status":"Trading","priceFilter":{"tickSize":"0.5"},"lotSizeFilter":{"minOrderQty":"1","qtyStep":"1"}},{"symbol":"ETHUSD","baseCoin":"ETH","quoteCoin":"USD","settleCoin":"ETH","contractType":"InversePerpetual","status":"Trading","priceFilter":{"tickSize":"0.01"},"lotSizeFilter":{"minOrderQty":"1","qtyStep":"1"}}]}}"#.to_owned()
    }

    fn mock_server(body: String) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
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
        });
        (format!("http://{address}"), server)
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

    fn catalog() -> MarketCatalog {
        let mut catalog = MarketCatalog::new();
        let bitcoin_id = AssetId::new("asset:bitcoin").unwrap();
        let usd_id = AssetId::new("asset:usd").unwrap();
        let bitcoin_code = AssetCode::new("BTC").unwrap();
        let usd_code = AssetCode::new("USD").unwrap();

        for asset in [
            Asset::new(bitcoin_id.clone(), bitcoin_code.clone(), "Bitcoin").unwrap(),
            Asset::new(usd_id.clone(), usd_code.clone(), "US Dollar").unwrap(),
        ] {
            catalog.register_asset(asset).unwrap();
        }
        for (code, id) in [("BTC", &bitcoin_id), ("USD", &usd_id)] {
            catalog
                .bind_asset_reference(
                    ExchangeAssetReference::new(Exchange::Bybit, code).unwrap(),
                    id.clone(),
                )
                .unwrap();
        }

        let terms = CanonicalDerivativeTerms::new(
            ContractKind::Perpetual,
            MarginModel::Inverse,
            bitcoin_id.clone(),
            bitcoin_id.clone(),
            CanonicalContractSize::new("1".parse::<Volume>().unwrap(), usd_id.clone()).unwrap(),
        );
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                InstrumentId::new("instrument:btc-usd-1usd-inverse-perpetual").unwrap(),
                bitcoin_id,
                usd_id,
                terms,
            ))
            .unwrap();

        catalog
    }

    fn revision() -> RulesRevision {
        RulesRevision::new(1).unwrap()
    }

    fn observed_at() -> MarketTimestamp {
        MarketTimestamp::from_unix_nanoseconds(1).unwrap()
    }

    fn fetched_page(
        service: &mut BybitInverseDiscoveryService,
    ) -> crate::market_data::bybit_discovery::BybitInverseFetchedPage {
        let job = service.submit_page("status:Trading").unwrap();
        block_on(job.receive()).unwrap()
    }

    #[test]
    fn commits_btc_and_eth_catalog_mappings_and_cursor_after_successful_page_application() {
        let (base_url, server) = mock_server(response_with_btc_and_eth());
        let mut service = service(&base_url);
        let fetched = fetched_page(&mut service);
        let mut catalog = load_embedded_manifest().unwrap().catalog().clone();

        let outcome = apply_fetched_page(
            &mut service,
            &fetched,
            &mut catalog,
            revision(),
            observed_at(),
        )
        .unwrap();

        assert_eq!(outcome.records_processed, 2);
        assert_eq!(outcome.listings_processed, 2);
        assert_eq!(outcome.listing_status_registered, 2);
        assert_eq!(outcome.trading_rules_registered, 2);
        assert_eq!(catalog.listing_count(), 2);
        assert_eq!(catalog.listing_status_listing_count(), 2);
        assert_eq!(
            service.expected_cursor("status:Trading"),
            Some("cursor-next")
        );

        service.shutdown().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn mapping_failure_preserves_catalog_and_cursor_until_explicit_failure_resolution() {
        let (base_url, server) = mock_server(response());
        let mut service = service(&base_url);
        let fetched = fetched_page(&mut service);
        let mut catalog = MarketCatalog::new();
        let original = catalog.clone();

        assert!(matches!(
            apply_fetched_page(
                &mut service,
                &fetched,
                &mut catalog,
                revision(),
                observed_at(),
            ),
            Err(BybitInverseDiscoveryApplicationError::Mapping(_))
        ));
        assert_eq!(catalog, original);
        assert_eq!(service.expected_cursor("status:Trading"), None);
        assert!(matches!(
            service.submit_page("status:Trading"),
            Err(BybitInverseDiscoveryServiceError::PendingRequest)
        ));
        service.fail_pending_request().unwrap();
        assert_eq!(
            service.partition_status("status:Trading"),
            Some(candela_ingestion::MarketDiscoveryPartitionExecutionStatus::Failed)
        );

        service.shutdown().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn batch_conflict_rolls_back_catalog_and_does_not_advance_cursor() {
        let (base_url, server) = mock_server(response());
        let mut service = service(&base_url);
        let fetched = fetched_page(&mut service);
        let mut catalog = catalog();

        let bitcoin_id = AssetId::new("asset:bitcoin").unwrap();
        let usd_id = AssetId::new("asset:usd").unwrap();
        let competing_terms = CanonicalDerivativeTerms::new(
            ContractKind::Perpetual,
            MarginModel::Inverse,
            bitcoin_id.clone(),
            bitcoin_id.clone(),
            CanonicalContractSize::new("2".parse::<Volume>().unwrap(), usd_id.clone()).unwrap(),
        );
        let competing_id =
            InstrumentId::new("instrument:btc-usd-1usd-inverse-perpetual-other").unwrap();
        catalog
            .register_instrument(CanonicalInstrument::new_derivative(
                competing_id.clone(),
                bitcoin_id,
                usd_id,
                competing_terms,
            ))
            .unwrap();
        let competing_listing = InstrumentListing::new(
            competing_id,
            Exchange::Bybit,
            candela_domain::instrument::Symbol::new("BTCUSD").unwrap(),
            MarketProduct::Derivative(DerivativeMarket::new(
                ContractKind::Perpetual,
                MarginModel::Inverse,
                AssetCode::new("BTC").unwrap(),
                AssetCode::new("BTC").unwrap(),
            )),
        );
        catalog.add_listing(competing_listing).unwrap();
        let original = catalog.clone();

        assert!(matches!(
            apply_fetched_page(
                &mut service,
                &fetched,
                &mut catalog,
                revision(),
                observed_at(),
            ),
            Err(BybitInverseDiscoveryApplicationError::Apply(_))
        ));
        assert_eq!(catalog, original);
        assert_eq!(service.expected_cursor("status:Trading"), None);
        service.fail_pending_request().unwrap();

        service.shutdown().unwrap();
        server.join().unwrap();
    }
}
