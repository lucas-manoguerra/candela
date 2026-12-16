//! Presentation state for the desktop market-data status indicator.

use super::catalog_runtime::MarketCatalogReadiness;

/// Bootstrap/readiness state that the desktop shell may display without owning the catalog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MarketDataStatus {
    /// The embedded reference-data artifact could not be loaded or validated.
    BootstrapFailed,
    /// The catalog owner started and reported its initial readiness.
    Catalog(MarketCatalogReadiness),
}

impl MarketDataStatus {
    /// Returns a user-facing description without implying a live network connection.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::BootstrapFailed => "Mercado: fallo de bootstrap; discovery deshabilitado",
            Self::Catalog(MarketCatalogReadiness::CanonicalReferenceDataIncomplete) => {
                "Mercado: referencias incompletas; discovery deshabilitado"
            }
            Self::Catalog(MarketCatalogReadiness::ProviderNotConfigured) => {
                "Mercado: proveedor no configurado"
            }
            Self::Catalog(MarketCatalogReadiness::Ready) => "Mercado: discovery configurado",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_bootstrap_failure_without_claiming_disconnection() {
        assert_eq!(
            MarketDataStatus::BootstrapFailed.label(),
            "Mercado: fallo de bootstrap; discovery deshabilitado"
        );
    }

    #[test]
    fn reports_incomplete_canonical_reference_data() {
        assert_eq!(
            MarketDataStatus::Catalog(MarketCatalogReadiness::CanonicalReferenceDataIncomplete)
                .label(),
            "Mercado: referencias incompletas; discovery deshabilitado"
        );
    }

    #[test]
    fn reports_missing_provider_configuration() {
        assert_eq!(
            MarketDataStatus::Catalog(MarketCatalogReadiness::ProviderNotConfigured).label(),
            "Mercado: proveedor no configurado"
        );
    }

    #[test]
    fn reports_configured_discovery_without_claiming_live_connectivity() {
        assert_eq!(
            MarketDataStatus::Catalog(MarketCatalogReadiness::Ready).label(),
            "Mercado: discovery configurado"
        );
    }
}
