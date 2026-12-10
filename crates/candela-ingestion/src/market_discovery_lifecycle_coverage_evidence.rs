//! Provenance and claim strength for normalized lifecycle coverage declarations.

use crate::MarketDiscoveryLifecycleCoverage;

/// The documented or observed basis supporting a lifecycle coverage declaration.
///
/// These variants classify what a source claims; they do not independently
/// verify the source or turn a caller assertion into a provider guarantee.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarketDiscoveryLifecycleCoverageEvidenceBasis {
    /// States observed in a concrete provider response; proves presence only.
    ObservedResponse,
    /// States the provider documents as included by the endpoint's default query.
    DocumentedDefaultResponse,
    /// States mapped to an explicit lifecycle filter by provider documentation.
    DocumentedLifecycleFilter,
    /// The provider explicitly documents the complete lifecycle-state universe
    /// for the exact endpoint scope represented by the partition.
    ///
    /// This is the strongest kind of claim and must only be used when the cited
    /// contract explicitly establishes exhaustiveness. No inference from a
    /// response array or a list of known states is sufficient.
    DocumentedExhaustiveLifecycleUniverse,
}

impl MarketDiscoveryLifecycleCoverageEvidenceBasis {
    /// Returns whether this basis explicitly claims an exhaustive lifecycle universe.
    ///
    /// This reports the claim category only; it does not validate the referenced source.
    pub const fn asserts_exhaustive_lifecycle_universe(self) -> bool {
        matches!(self, Self::DocumentedExhaustiveLifecycleUniverse)
    }
}

/// Auditable provenance attached to a partition's declared lifecycle coverage.
///
/// The record binds a normalized state set to a claim category and a stable source
/// reference (for example, a provider documentation URL or a reviewed internal
/// evidence record). The source content must be reviewed by the provider adapter
/// maintainer. This type stores that assertion; it does not fetch, authenticate,
/// or independently verify external documentation.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MarketDiscoveryLifecycleCoverageEvidence {
    coverage: MarketDiscoveryLifecycleCoverage,
    basis: MarketDiscoveryLifecycleCoverageEvidenceBasis,
    source_reference: String,
}

impl MarketDiscoveryLifecycleCoverageEvidence {
    /// Creates evidence metadata for a lifecycle coverage declaration.
    pub fn new(
        coverage: MarketDiscoveryLifecycleCoverage,
        basis: MarketDiscoveryLifecycleCoverageEvidenceBasis,
        source_reference: impl Into<String>,
    ) -> Result<Self, MarketDiscoveryLifecycleCoverageEvidenceError> {
        let source_reference = source_reference.into();
        if source_reference.trim().is_empty() {
            return Err(MarketDiscoveryLifecycleCoverageEvidenceError::EmptySourceReference);
        }

        Ok(Self {
            coverage,
            basis,
            source_reference,
        })
    }

    /// Returns the normalized lifecycle states described by this evidence record.
    pub fn coverage(&self) -> &MarketDiscoveryLifecycleCoverage {
        &self.coverage
    }

    /// Returns the kind of provider claim or observation recorded by this evidence.
    pub const fn basis(&self) -> MarketDiscoveryLifecycleCoverageEvidenceBasis {
        self.basis
    }

    /// Returns the exact source reference supplied by the caller.
    pub fn source_reference(&self) -> &str {
        &self.source_reference
    }
}

/// Invalid lifecycle coverage evidence metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryLifecycleCoverageEvidenceError {
    /// A stable source reference must be supplied.
    #[error("market discovery lifecycle coverage evidence requires a source reference")]
    EmptySourceReference,
}

#[cfg(test)]
mod tests {
    use super::*;
    use candela_domain::instrument::TradingStatus;

    fn coverage() -> MarketDiscoveryLifecycleCoverage {
        MarketDiscoveryLifecycleCoverage::new([TradingStatus::PreLaunch, TradingStatus::Trading])
            .unwrap()
    }

    #[test]
    fn preserves_basis_coverage_and_exact_source_reference() {
        let evidence = MarketDiscoveryLifecycleCoverageEvidence::new(
            coverage(),
            MarketDiscoveryLifecycleCoverageEvidenceBasis::DocumentedLifecycleFilter,
            "https://provider.example/docs/instruments#status-filter",
        )
        .unwrap();

        assert_eq!(
            evidence.basis(),
            MarketDiscoveryLifecycleCoverageEvidenceBasis::DocumentedLifecycleFilter
        );
        assert_eq!(evidence.coverage(), &coverage());
        assert_eq!(
            evidence.source_reference(),
            "https://provider.example/docs/instruments#status-filter"
        );
    }

    #[test]
    fn rejects_empty_or_whitespace_source_references() {
        for source in ["", " \t\n"] {
            assert_eq!(
                MarketDiscoveryLifecycleCoverageEvidence::new(
                    coverage(),
                    MarketDiscoveryLifecycleCoverageEvidenceBasis::ObservedResponse,
                    source,
                ),
                Err(MarketDiscoveryLifecycleCoverageEvidenceError::EmptySourceReference)
            );
        }
    }

    #[test]
    fn only_explicit_exhaustive_contract_basis_makes_that_claim() {
        assert!(
            !MarketDiscoveryLifecycleCoverageEvidenceBasis::ObservedResponse
                .asserts_exhaustive_lifecycle_universe()
        );
        assert!(
            !MarketDiscoveryLifecycleCoverageEvidenceBasis::DocumentedDefaultResponse
                .asserts_exhaustive_lifecycle_universe()
        );
        assert!(
            !MarketDiscoveryLifecycleCoverageEvidenceBasis::DocumentedLifecycleFilter
                .asserts_exhaustive_lifecycle_universe()
        );
        assert!(
            MarketDiscoveryLifecycleCoverageEvidenceBasis::DocumentedExhaustiveLifecycleUniverse
                .asserts_exhaustive_lifecycle_universe()
        );
    }
}
