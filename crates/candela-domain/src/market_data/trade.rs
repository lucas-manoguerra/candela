use super::{MarketTimestamp, Price, Volume};

/// Stable tie-breaker for trades sharing an identical timestamp.
///
/// The ingestion boundary supplies this value, using a provider sequence when
/// available or a stable per-instrument sequence otherwise.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TradeSequence(u64);

impl TradeSequence {
    /// Creates a trade sequence value. Zero is a valid first sequence.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the underlying sequence value.
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// A normalized market trade observation for one instrument.
///
/// Instrument identity belongs to the containing `MarketTradeSeries`. Ordering
/// is determined by UTC timestamp and then by the stable trade sequence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MarketTrade {
    timestamp: MarketTimestamp,
    sequence: TradeSequence,
    price: Price,
    volume: Volume,
}

impl MarketTrade {
    /// Creates a trade from validated timestamp, sequence, price, and volume values.
    pub const fn new(
        timestamp: MarketTimestamp,
        sequence: TradeSequence,
        price: Price,
        volume: Volume,
    ) -> Self {
        Self {
            timestamp,
            sequence,
            price,
            volume,
        }
    }

    /// Returns the absolute UTC execution timestamp.
    pub const fn timestamp(self) -> MarketTimestamp {
        self.timestamp
    }

    /// Returns the deterministic tie-breaker for equal timestamps.
    pub const fn sequence(self) -> TradeSequence {
        self.sequence
    }

    /// Returns the exact decimal execution price.
    pub const fn price(self) -> Price {
        self.price
    }

    /// Returns the exact non-negative traded volume.
    pub const fn volume(self) -> Volume {
        self.volume
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_exact_trade_values_and_sequence() {
        let timestamp = MarketTimestamp::from_unix_nanoseconds(1_735_689_600_123_456_789).unwrap();
        let price = "123.45678901".parse().unwrap();
        let volume = "0.00000025".parse().unwrap();
        let trade = MarketTrade::new(timestamp, TradeSequence::new(42), price, volume);

        assert_eq!(trade.timestamp(), timestamp);
        assert_eq!(trade.sequence().value(), 42);
        assert_eq!(trade.price().to_string(), "123.45678901");
        assert_eq!(trade.volume().to_string(), "0.00000025");
    }
}
