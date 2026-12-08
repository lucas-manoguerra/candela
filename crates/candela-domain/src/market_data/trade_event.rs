use std::{fmt, num::NonZeroU64};

use thiserror::Error;

use crate::{market_data::MarketTrade, validation::is_valid_non_empty_trimmed_text};

/// Error returned for invalid trade identity or revision values.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum TradeIdentityError {
    /// An opaque identifier was empty, untrimmed, or contained control characters.
    #[error("trade identity must be non-empty, trimmed, and contain no control characters")]
    InvalidIdentifier,
    /// Revision zero is reserved and cannot identify a lifecycle version.
    #[error("trade revision must be greater than zero")]
    ZeroRevision,
}

macro_rules! opaque_identifier {
    ($name:ident, $description:literal) => {
        #[doc = $description]
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(String);

        impl $name {
            /// Creates an opaque identifier from non-empty trimmed text.
            pub fn new(value: impl Into<String>) -> Result<Self, TradeIdentityError> {
                let value = value.into();
                if !is_valid_non_empty_trimmed_text(&value) {
                    return Err(TradeIdentityError::InvalidIdentifier);
                }
                Ok(Self(value))
            }

            /// Returns the underlying opaque identifier.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }
    };
}

opaque_identifier!(
    MarketTradeId,
    "Canonical identity of one logical execution within an instrument-scoped trade ledger."
);
opaque_identifier!(
    TradeSourceId,
    "Opaque namespace identifying the provider/feed scope of an external trade identifier."
);
opaque_identifier!(
    ExternalTradeId,
    "Provider-assigned execution identifier, unique only within its source namespace."
);

/// Provider-scoped identity retained as optional provenance for a normalized trade.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TradeSourceIdentity {
    source: TradeSourceId,
    external_trade_id: ExternalTradeId,
}

impl TradeSourceIdentity {
    /// Creates a source identity from its namespace and provider-assigned execution ID.
    pub const fn new(source: TradeSourceId, external_trade_id: ExternalTradeId) -> Self {
        Self {
            source,
            external_trade_id,
        }
    }

    /// Returns the provider/feed namespace.
    pub const fn source(&self) -> &TradeSourceId {
        &self.source
    }

    /// Returns the provider-assigned execution identifier.
    pub const fn external_trade_id(&self) -> &ExternalTradeId {
        &self.external_trade_id
    }
}

/// Monotonic, non-zero revision number for one canonical trade identity.
///
/// Revisions start at one and need not be contiguous.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TradeRevision(NonZeroU64);

impl TradeRevision {
    /// Creates a revision. Zero is reserved and rejected.
    pub fn new(value: u64) -> Result<Self, TradeIdentityError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(TradeIdentityError::ZeroRevision)
    }

    /// Returns the non-zero revision number.
    pub const fn value(self) -> u64 {
        self.0.get()
    }
}

/// A normalized lifecycle event for one logical market execution.
///
/// The canonical ID is independent of the trade's ordering key. New and corrected
/// events carry a complete replacement observation; cancellation carries none.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MarketTradeEvent {
    /// Establishes a canonical trade identity and its initial normalized observation.
    New {
        /// Stable identity within the consuming instrument-scoped ledger.
        trade_id: MarketTradeId,
        /// First lifecycle revision (normally one).
        revision: TradeRevision,
        /// Optional provider/feed identity for provenance and adapter reconciliation.
        source_identity: Option<TradeSourceIdentity>,
        /// Complete normalized execution observation.
        trade: MarketTrade,
    },
    /// Replaces the complete normalized observation for an existing trade identity.
    Corrected {
        /// Stable identity of the logical execution being revised.
        trade_id: MarketTradeId,
        /// Newer lifecycle revision for this identity.
        revision: TradeRevision,
        /// Optional provider/feed identity for provenance and adapter reconciliation.
        source_identity: Option<TradeSourceIdentity>,
        /// Complete replacement observation, which may change its ordering key.
        trade: MarketTrade,
    },
    /// Retracts an existing logical execution.
    Cancelled {
        /// Stable identity of the logical execution being retracted.
        trade_id: MarketTradeId,
        /// Newer lifecycle revision for this identity.
        revision: TradeRevision,
        /// Optional provider/feed identity for provenance and adapter reconciliation.
        source_identity: Option<TradeSourceIdentity>,
    },
}

impl MarketTradeEvent {
    /// Returns the canonical identity affected by this event.
    pub const fn trade_id(&self) -> &MarketTradeId {
        match self {
            Self::New { trade_id, .. }
            | Self::Corrected { trade_id, .. }
            | Self::Cancelled { trade_id, .. } => trade_id,
        }
    }

    /// Returns the lifecycle revision carried by this event.
    pub const fn revision(&self) -> TradeRevision {
        match self {
            Self::New { revision, .. }
            | Self::Corrected { revision, .. }
            | Self::Cancelled { revision, .. } => *revision,
        }
    }

    /// Returns the optional provider/feed identity carried by this event.
    pub const fn source_identity(&self) -> Option<&TradeSourceIdentity> {
        match self {
            Self::New {
                source_identity, ..
            }
            | Self::Corrected {
                source_identity, ..
            }
            | Self::Cancelled {
                source_identity, ..
            } => source_identity.as_ref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market_data::{MarketTimestamp, Price, TradeSequence, Volume};

    fn sample_trade(timestamp: i128) -> MarketTrade {
        MarketTrade::new(
            MarketTimestamp::from_unix_nanoseconds(timestamp).unwrap(),
            TradeSequence::new(1),
            "123.45".parse::<Price>().unwrap(),
            "2.5".parse::<Volume>().unwrap(),
        )
    }

    #[test]
    fn opaque_identifiers_reject_empty_or_invalid_text() {
        assert_eq!(
            MarketTradeId::new(""),
            Err(TradeIdentityError::InvalidIdentifier)
        );
        assert_eq!(
            TradeSourceId::new(" source"),
            Err(TradeIdentityError::InvalidIdentifier)
        );
        assert_eq!(
            ExternalTradeId::new("provider\ntrade"),
            Err(TradeIdentityError::InvalidIdentifier)
        );
        assert_eq!(MarketTradeId::new("trade-1").unwrap().as_str(), "trade-1");
    }

    #[test]
    fn source_identity_keeps_namespace_separate_from_external_id() {
        let first = TradeSourceIdentity::new(
            TradeSourceId::new("feed-a").unwrap(),
            ExternalTradeId::new("42").unwrap(),
        );
        let second = TradeSourceIdentity::new(
            TradeSourceId::new("feed-b").unwrap(),
            ExternalTradeId::new("42").unwrap(),
        );

        assert_ne!(first, second);
        assert_eq!(first.external_trade_id().as_str(), "42");
        assert_eq!(first.source().as_str(), "feed-a");
    }

    #[test]
    fn revisions_are_non_zero_and_orderable() {
        assert_eq!(TradeRevision::new(0), Err(TradeIdentityError::ZeroRevision));
        assert!(TradeRevision::new(2).unwrap() > TradeRevision::new(1).unwrap());
        assert_eq!(TradeRevision::new(7).unwrap().value(), 7);
    }

    #[test]
    fn lifecycle_events_expose_identity_revision_and_source() {
        let trade_id = MarketTradeId::new("canonical-1").unwrap();
        let source = TradeSourceIdentity::new(
            TradeSourceId::new("feed-a").unwrap(),
            ExternalTradeId::new("external-9").unwrap(),
        );
        let new = MarketTradeEvent::New {
            trade_id: trade_id.clone(),
            revision: TradeRevision::new(1).unwrap(),
            source_identity: Some(source.clone()),
            trade: sample_trade(10),
        };
        let corrected = MarketTradeEvent::Corrected {
            trade_id: trade_id.clone(),
            revision: TradeRevision::new(2).unwrap(),
            source_identity: Some(source.clone()),
            trade: sample_trade(20),
        };
        let cancelled = MarketTradeEvent::Cancelled {
            trade_id: trade_id.clone(),
            revision: TradeRevision::new(3).unwrap(),
            source_identity: Some(source.clone()),
        };

        for event in [&new, &corrected, &cancelled] {
            assert_eq!(event.trade_id(), &trade_id);
            assert_eq!(event.source_identity(), Some(&source));
        }
        assert_eq!(new.revision().value(), 1);
        assert_eq!(corrected.revision().value(), 2);
        assert_eq!(cancelled.revision().value(), 3);
    }
}
