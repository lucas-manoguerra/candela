//! Stable provider-operation identity for a declared market discovery query.

use crate::MarketDiscoveryEffectiveQueryScope;

/// Describes one provider-owned operation and its declared effective query scope.
///
/// The operation identifier is an opaque, stable caller-defined key (not a URL,
/// endpoint path, credential, or wire request). The descriptor correlates the
/// operation's semantic identity with its declared scope; it does not capture or
/// prove that a request was constructed, sent, or accepted by the provider.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoveryQueryDescriptor {
    operation_id: String,
    effective_scope: MarketDiscoveryEffectiveQueryScope,
}

impl MarketDiscoveryQueryDescriptor {
    /// Creates a descriptor with a non-empty provider-operation identifier.
    ///
    /// The identifier is preserved exactly. Callers must not include secrets,
    /// API keys, signatures, or other credential material.
    pub fn new(
        operation_id: impl Into<String>,
        effective_scope: MarketDiscoveryEffectiveQueryScope,
    ) -> Result<Self, MarketDiscoveryQueryDescriptorError> {
        let operation_id = operation_id.into();
        if operation_id.trim().is_empty() {
            return Err(MarketDiscoveryQueryDescriptorError::EmptyOperationId);
        }

        Ok(Self {
            operation_id,
            effective_scope,
        })
    }

    /// Returns the exact opaque provider-operation identifier.
    pub fn operation_id(&self) -> &str {
        &self.operation_id
    }

    /// Returns the declared effective query scope associated with this operation.
    pub fn effective_scope(&self) -> &MarketDiscoveryEffectiveQueryScope {
        &self.effective_scope
    }
}

/// Validation failure when declaring a market discovery query descriptor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryQueryDescriptorError {
    /// The provider-operation identifier is empty or whitespace-only.
    #[error("market discovery query operation identifier must not be empty")]
    EmptyOperationId,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MarketDiscoveryCoverage, MarketDiscoveryMarketFamily, MarketDiscoveryQueryParameter,
        MarketDiscoveryScope,
    };
    use candela_domain::market::Exchange;

    fn effective_scope() -> MarketDiscoveryEffectiveQueryScope {
        MarketDiscoveryEffectiveQueryScope::new(
            MarketDiscoveryScope::new(
                Exchange::Bybit,
                MarketDiscoveryMarketFamily::LinearDerivatives,
                MarketDiscoveryCoverage::FullMarket,
            ),
            [MarketDiscoveryQueryParameter::new("category", "linear").unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn preserves_operation_identity_and_effective_scope() {
        let scope = effective_scope();
        let descriptor =
            MarketDiscoveryQueryDescriptor::new("bybit:v5:instruments", scope.clone()).unwrap();

        assert_eq!(descriptor.operation_id(), "bybit:v5:instruments");
        assert_eq!(descriptor.effective_scope(), &scope);
    }

    #[test]
    fn rejects_empty_or_whitespace_operation_identifiers() {
        assert_eq!(
            MarketDiscoveryQueryDescriptor::new(" \t", effective_scope()),
            Err(MarketDiscoveryQueryDescriptorError::EmptyOperationId)
        );
    }

    #[test]
    fn preserves_opaque_operation_identifier_without_normalization() {
        let descriptor =
            MarketDiscoveryQueryDescriptor::new(" provider:operation ", effective_scope()).unwrap();

        assert_eq!(descriptor.operation_id(), " provider:operation ");
    }
}
