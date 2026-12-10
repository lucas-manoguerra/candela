//! Explicit caller-declared query parameters for a market discovery scope.

use crate::MarketDiscoveryScope;

/// One non-secret parameter that can restrict or shape a provider query.
///
/// Keys identify provider-specific query semantics (for example `category`,
/// `base_coin`, or `status`). Values are opaque and must be canonicalized by
/// the provider adapter before construction. Never place credentials, API
/// keys, signatures, or other secrets in this type.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MarketDiscoveryQueryParameter {
    key: String,
    value: String,
}

impl MarketDiscoveryQueryParameter {
    /// Creates a parameter while preserving its exact non-empty key and value.
    pub fn new(
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<Self, MarketDiscoveryQueryParameterError> {
        let key = key.into();
        let value = value.into();
        if key.trim().is_empty() {
            return Err(MarketDiscoveryQueryParameterError::EmptyKey);
        }
        if value.trim().is_empty() {
            return Err(MarketDiscoveryQueryParameterError::EmptyValue);
        }
        Ok(Self { key, value })
    }

    /// Returns the exact provider-specific parameter key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Returns the exact opaque parameter value.
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// Validation failure when declaring a query parameter.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryQueryParameterError {
    /// The parameter key is empty or whitespace-only.
    #[error("market discovery query parameter key must not be empty")]
    EmptyKey,
    /// The parameter value is empty or whitespace-only.
    #[error("market discovery query parameter value must not be empty")]
    EmptyValue,
}

/// Caller-declared effective query scope, including non-secret query parameters.
///
/// Parameters are sorted by key and value to make equality deterministic,
/// independent of declaration order. Duplicate keys are rejected: callers
/// must encode repeated values in one provider-canonical value. This records
/// declared intent only; it does not observe the actual HTTP request, prove
/// that every restricting parameter was supplied, or establish exhaustive
/// provider coverage. Provider adapters remain responsible for canonicalizing
/// values and excluding secrets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDiscoveryEffectiveQueryScope {
    scope: MarketDiscoveryScope,
    parameters: Vec<MarketDiscoveryQueryParameter>,
}

impl MarketDiscoveryEffectiveQueryScope {
    /// Creates an effective query scope with a validated parameter set.
    pub fn new(
        scope: MarketDiscoveryScope,
        parameters: impl IntoIterator<Item = MarketDiscoveryQueryParameter>,
    ) -> Result<Self, MarketDiscoveryEffectiveQueryScopeError> {
        let mut parameters: Vec<_> = parameters.into_iter().collect();
        parameters.sort_unstable();
        for pair in parameters.windows(2) {
            if pair[0].key == pair[1].key {
                return Err(MarketDiscoveryEffectiveQueryScopeError::DuplicateKey(
                    pair[0].key.clone(),
                ));
            }
        }
        Ok(Self { scope, parameters })
    }

    /// Returns the exchange, market family, and declared coverage intent.
    pub const fn scope(&self) -> MarketDiscoveryScope {
        self.scope
    }

    /// Returns parameters in deterministic key order.
    pub fn parameters(&self) -> &[MarketDiscoveryQueryParameter] {
        &self.parameters
    }

    /// Returns the value for an exact provider-specific key, if declared.
    pub fn parameter(&self, key: &str) -> Option<&str> {
        self.parameters
            .binary_search_by(|parameter| parameter.key.as_str().cmp(key))
            .ok()
            .map(|index| self.parameters[index].value())
    }
}

/// Validation failure when declaring an effective query scope.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryEffectiveQueryScopeError {
    /// A query parameter key was declared more than once.
    #[error("market discovery query parameter key is duplicated: {0}")]
    DuplicateKey(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MarketDiscoveryCoverage, MarketDiscoveryMarketFamily};
    use candela_domain::market::Exchange;

    fn scope() -> MarketDiscoveryScope {
        MarketDiscoveryScope::new(
            Exchange::Bybit,
            MarketDiscoveryMarketFamily::LinearDerivatives,
            MarketDiscoveryCoverage::FullMarket,
        )
    }

    fn parameter(key: &str, value: &str) -> MarketDiscoveryQueryParameter {
        MarketDiscoveryQueryParameter::new(key, value).unwrap()
    }

    #[test]
    fn sorts_parameters_for_order_independent_equality() {
        let first = MarketDiscoveryEffectiveQueryScope::new(
            scope(),
            [
                parameter("status", "Trading"),
                parameter("category", "linear"),
            ],
        )
        .unwrap();
        let second = MarketDiscoveryEffectiveQueryScope::new(
            scope(),
            [
                parameter("category", "linear"),
                parameter("status", "Trading"),
            ],
        )
        .unwrap();

        assert_eq!(first, second);
        assert_eq!(first.parameters()[0].key(), "category");
    }

    #[test]
    fn rejects_duplicate_parameter_keys() {
        assert_eq!(
            MarketDiscoveryEffectiveQueryScope::new(
                scope(),
                [
                    parameter("status", "Trading"),
                    parameter("status", "PreLaunch")
                ],
            ),
            Err(MarketDiscoveryEffectiveQueryScopeError::DuplicateKey(
                "status".to_owned()
            ))
        );
    }

    #[test]
    fn rejects_empty_parameter_keys_and_values() {
        assert_eq!(
            MarketDiscoveryQueryParameter::new("  ", "linear"),
            Err(MarketDiscoveryQueryParameterError::EmptyKey)
        );
        assert_eq!(
            MarketDiscoveryQueryParameter::new("category", "\t"),
            Err(MarketDiscoveryQueryParameterError::EmptyValue)
        );
    }

    #[test]
    fn exposes_exact_parameter_values_without_normalizing_them() {
        let query =
            MarketDiscoveryEffectiveQueryScope::new(scope(), [parameter("base_coin", " BTC ")])
                .unwrap();

        assert_eq!(query.parameter("base_coin"), Some(" BTC "));
        assert_eq!(query.parameter("missing"), None);
    }
}
