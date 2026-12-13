//! Caller-supplied provenance for market discovery snapshot consistency.

/// The basis asserted for consistency across a market discovery traversal.
///
/// These variants classify the source of a consistency claim. They do not
/// independently verify provider behavior, token continuity, or policy execution.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarketDiscoverySnapshotConsistencyBasis {
    /// A provider-issued token is asserted to bind every response in the snapshot.
    ProviderSnapshotToken,
    /// Provider documentation explicitly guarantees point-in-time consistency.
    DocumentedPointInTimeGuarantee,
    /// A caller-defined conservative confirmation policy is used instead.
    ConservativeConfirmationPolicy,
}

/// Provenance and optional provider token for a snapshot consistency assertion.
///
/// This value is caller-supplied metadata. Constructing it does not prove that
/// all pages used the same token, that a provider guarantee applies to the exact
/// endpoint scope, or that a confirmation policy was actually executed. The
/// caller must validate those conditions before relying on the assertion.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MarketDiscoverySnapshotConsistencyEvidence {
    basis: MarketDiscoverySnapshotConsistencyBasis,
    source_reference: String,
    snapshot_token: Option<String>,
}

impl MarketDiscoverySnapshotConsistencyEvidence {
    /// Records a provider-issued token asserted to bind the complete traversal.
    ///
    /// The caller is responsible for confirming that every relevant response
    /// used this exact token and that the provider documents its semantics.
    pub fn from_provider_snapshot_token(
        snapshot_token: impl Into<String>,
        source_reference: impl Into<String>,
    ) -> Result<Self, MarketDiscoverySnapshotConsistencyEvidenceError> {
        let snapshot_token = snapshot_token.into();
        if snapshot_token.trim().is_empty() {
            return Err(MarketDiscoverySnapshotConsistencyEvidenceError::EmptySnapshotToken);
        }

        Self::new(
            MarketDiscoverySnapshotConsistencyBasis::ProviderSnapshotToken,
            source_reference.into(),
            Some(snapshot_token),
        )
    }

    /// Records a documented provider guarantee of point-in-time consistency.
    pub fn from_documented_provider_guarantee(
        source_reference: impl Into<String>,
    ) -> Result<Self, MarketDiscoverySnapshotConsistencyEvidenceError> {
        Self::new(
            MarketDiscoverySnapshotConsistencyBasis::DocumentedPointInTimeGuarantee,
            source_reference.into(),
            None,
        )
    }

    /// Records a caller-defined conservative confirmation policy.
    ///
    /// The reference should identify the policy and its version. This metadata
    /// does not establish that the policy's confirmation steps were executed.
    pub fn from_confirmation_policy(
        policy_reference: impl Into<String>,
    ) -> Result<Self, MarketDiscoverySnapshotConsistencyEvidenceError> {
        Self::new(
            MarketDiscoverySnapshotConsistencyBasis::ConservativeConfirmationPolicy,
            policy_reference.into(),
            None,
        )
    }

    fn new(
        basis: MarketDiscoverySnapshotConsistencyBasis,
        source_reference: String,
        snapshot_token: Option<String>,
    ) -> Result<Self, MarketDiscoverySnapshotConsistencyEvidenceError> {
        if source_reference.trim().is_empty() {
            return Err(MarketDiscoverySnapshotConsistencyEvidenceError::EmptySourceReference);
        }

        Ok(Self {
            basis,
            source_reference,
            snapshot_token,
        })
    }

    /// Returns the asserted basis for snapshot consistency.
    pub const fn basis(&self) -> MarketDiscoverySnapshotConsistencyBasis {
        self.basis
    }

    /// Returns the exact documentation or policy reference supplied by the caller.
    pub fn source_reference(&self) -> &str {
        &self.source_reference
    }

    /// Returns the exact provider-issued snapshot token, when this basis uses one.
    pub fn snapshot_token(&self) -> Option<&str> {
        self.snapshot_token.as_deref()
    }
}

/// Invalid snapshot consistency evidence metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoverySnapshotConsistencyEvidenceError {
    /// A stable provider documentation or policy reference must be supplied.
    #[error("market discovery snapshot consistency evidence requires a source reference")]
    EmptySourceReference,
    /// A provider snapshot token must not be empty or whitespace-only.
    #[error("market discovery snapshot consistency evidence requires a non-empty provider token")]
    EmptySnapshotToken,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_provider_token_and_its_documented_source() {
        let evidence = MarketDiscoverySnapshotConsistencyEvidence::from_provider_snapshot_token(
            "snapshot-opaque-123",
            "https://provider.example/docs/snapshot-token",
        )
        .unwrap();

        assert_eq!(
            evidence.basis(),
            MarketDiscoverySnapshotConsistencyBasis::ProviderSnapshotToken
        );
        assert_eq!(evidence.snapshot_token(), Some("snapshot-opaque-123"));
        assert_eq!(
            evidence.source_reference(),
            "https://provider.example/docs/snapshot-token"
        );
    }

    #[test]
    fn records_documented_point_in_time_guarantee_without_a_token() {
        let evidence =
            MarketDiscoverySnapshotConsistencyEvidence::from_documented_provider_guarantee(
                "provider-docs#point-in-time",
            )
            .unwrap();

        assert_eq!(
            evidence.basis(),
            MarketDiscoverySnapshotConsistencyBasis::DocumentedPointInTimeGuarantee
        );
        assert!(evidence.snapshot_token().is_none());
    }

    #[test]
    fn records_explicit_confirmation_policy_without_claiming_provider_guarantees() {
        let evidence = MarketDiscoverySnapshotConsistencyEvidence::from_confirmation_policy(
            "candela-policy:snapshot-confirmation:v1",
        )
        .unwrap();

        assert_eq!(
            evidence.basis(),
            MarketDiscoverySnapshotConsistencyBasis::ConservativeConfirmationPolicy
        );
        assert!(evidence.snapshot_token().is_none());
        assert_eq!(
            evidence.source_reference(),
            "candela-policy:snapshot-confirmation:v1"
        );
    }

    #[test]
    fn rejects_empty_or_whitespace_only_references_and_tokens() {
        for reference in ["", " \t\n"] {
            assert_eq!(
                MarketDiscoverySnapshotConsistencyEvidence::from_documented_provider_guarantee(
                    reference,
                ),
                Err(MarketDiscoverySnapshotConsistencyEvidenceError::EmptySourceReference)
            );
        }

        for token in ["", " \t\n"] {
            assert_eq!(
                MarketDiscoverySnapshotConsistencyEvidence::from_provider_snapshot_token(
                    token,
                    "provider-docs#token",
                ),
                Err(MarketDiscoverySnapshotConsistencyEvidenceError::EmptySnapshotToken)
            );
        }
    }
}
