//! Declared normalized lifecycle-state coverage for a market discovery partition.

use candela_domain::instrument::TradingStatus;

/// A non-empty declaration of normalized lifecycle states targeted by one partition.
///
/// This records the partition's intended lifecycle-state coverage only. It is
/// not provider evidence that the endpoint returns those states, nor proof that
/// the complete market universe is covered. `Unknown` is excluded because it
/// represents an unrecognized observation, not a queryable lifecycle state.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct MarketDiscoveryLifecycleCoverage {
    states: Vec<TradingStatus>,
}

impl Ord for MarketDiscoveryLifecycleCoverage {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.states
            .iter()
            .map(|state| lifecycle_state_order(*state))
            .cmp(
                other
                    .states
                    .iter()
                    .map(|state| lifecycle_state_order(*state)),
            )
    }
}

impl PartialOrd for MarketDiscoveryLifecycleCoverage {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn lifecycle_state_order(state: TradingStatus) -> u8 {
    match state {
        TradingStatus::Unknown => 0,
        TradingStatus::PreLaunch => 1,
        TradingStatus::Trading => 2,
        TradingStatus::Suspended => 3,
        TradingStatus::Delisted => 4,
    }
}
impl MarketDiscoveryLifecycleCoverage {
    /// Creates a coverage declaration with unique, recognized lifecycle states.
    pub fn new(
        states: impl IntoIterator<Item = TradingStatus>,
    ) -> Result<Self, MarketDiscoveryLifecycleCoverageError> {
        let mut unique = Vec::new();

        for state in states {
            if state == TradingStatus::Unknown {
                return Err(MarketDiscoveryLifecycleCoverageError::UnknownState);
            }
            if unique.contains(&state) {
                return Err(MarketDiscoveryLifecycleCoverageError::DuplicateState(state));
            }
            unique.push(state);
        }

        if unique.is_empty() {
            return Err(MarketDiscoveryLifecycleCoverageError::Empty);
        }

        Ok(Self { states: unique })
    }

    /// Returns the declared states in their original declaration order.
    pub fn states(&self) -> &[TradingStatus] {
        &self.states
    }

    /// Returns whether this declaration includes the supplied recognized state.
    ///
    /// `Unknown` is never covered, even if the provider returned an unrecognized
    /// raw state that was normalized to `Unknown`.
    pub fn covers(&self, state: TradingStatus) -> bool {
        state != TradingStatus::Unknown && self.states.contains(&state)
    }
}

/// Invalid normalized lifecycle-state coverage declaration.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum MarketDiscoveryLifecycleCoverageError {
    /// At least one lifecycle state must be declared.
    #[error("market discovery lifecycle coverage must contain at least one state")]
    Empty,
    /// Unknown is an observation fallback, not a lifecycle state that can be queried.
    #[error("unknown is not a valid market discovery lifecycle coverage state")]
    UnknownState,
    /// A lifecycle state may appear only once in a declaration.
    #[error("market discovery lifecycle coverage contains a duplicate state: {0:?}")]
    DuplicateState(TradingStatus),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_declared_order_and_reports_membership() {
        let coverage = MarketDiscoveryLifecycleCoverage::new([
            TradingStatus::PreLaunch,
            TradingStatus::Trading,
            TradingStatus::Suspended,
        ])
        .unwrap();

        assert_eq!(
            coverage.states(),
            &[
                TradingStatus::PreLaunch,
                TradingStatus::Trading,
                TradingStatus::Suspended,
            ]
        );
        assert!(coverage.covers(TradingStatus::Trading));
        assert!(!coverage.covers(TradingStatus::Delisted));
        assert!(!coverage.covers(TradingStatus::Unknown));
    }

    #[test]
    fn rejects_empty_coverage() {
        assert_eq!(
            MarketDiscoveryLifecycleCoverage::new([]),
            Err(MarketDiscoveryLifecycleCoverageError::Empty)
        );
    }

    #[test]
    fn rejects_unknown_state() {
        assert_eq!(
            MarketDiscoveryLifecycleCoverage::new([TradingStatus::Unknown]),
            Err(MarketDiscoveryLifecycleCoverageError::UnknownState)
        );
    }

    #[test]
    fn rejects_duplicate_states_without_normalizing_order() {
        assert_eq!(
            MarketDiscoveryLifecycleCoverage::new([
                TradingStatus::Trading,
                TradingStatus::PreLaunch,
                TradingStatus::Trading,
            ]),
            Err(MarketDiscoveryLifecycleCoverageError::DuplicateState(
                TradingStatus::Trading
            ))
        );
    }
}
