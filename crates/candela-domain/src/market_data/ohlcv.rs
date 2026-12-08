use super::{Ohlc, Volume};

/// Open-high-low-close prices and non-negative traded volume for one bar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ohlcv {
    ohlc: Ohlc,
    volume: Volume,
}

impl Ohlcv {
    /// Combines validated OHLC prices with validated volume.
    pub const fn new(ohlc: Ohlc, volume: Volume) -> Self {
        Self { ohlc, volume }
    }

    /// Returns the validated OHLC prices.
    pub const fn ohlc(self) -> Ohlc {
        self.ohlc
    }

    /// Returns the non-negative traded volume.
    pub const fn volume(self) -> Volume {
        self.volume
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market_data::Price;

    #[test]
    fn combines_ohlc_prices_and_volume_without_float_conversion() {
        let ohlc = Ohlc::new(
            "10.00000001".parse::<Price>().unwrap(),
            "12.00000001".parse().unwrap(),
            "9.99999999".parse().unwrap(),
            "11.50000001".parse().unwrap(),
        )
        .unwrap();
        let volume = "123456.00000001".parse::<Volume>().unwrap();
        let bar = Ohlcv::new(ohlc, volume);

        assert_eq!(bar.ohlc().close().to_string(), "11.50000001");
        assert_eq!(bar.volume().to_string(), "123456.00000001");
    }
}
