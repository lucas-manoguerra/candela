//! App-side projection of market-bar closes into technical indicator series.

use candela_chart::{
    data::{DataError, Observation, SeriesBuffer},
    indicators::{RelativeStrengthIndex, RelativeStrengthIndexError},
    values::{FiniteValue, Ohlc},
};
use thiserror::Error;

/// Projects OHLC observations into a timestamp-aligned Wilder RSI series.
///
/// The result retains every source timestamp, including warm-up whitespace.
pub(crate) fn project_relative_strength_index(
    observations: &[Observation<Ohlc>],
    period: usize,
) -> Result<SeriesBuffer<FiniteValue>, IndicatorProjectionError> {
    let closes = observations
        .iter()
        .map(|observation| match observation.value_ref() {
            Some(ohlc) => Observation::value(observation.time(), FiniteValue::new(ohlc.close())?),
            None => Ok(Observation::whitespace(observation.time())),
        })
        .collect::<Result<Vec<_>, DataError>>()?;

    let values = RelativeStrengthIndex::new(period)?.calculate(&closes)?;
    let mut series = SeriesBuffer::new();
    series.replace_all(values)?;
    Ok(series)
}

/// Errors produced while projecting app market data into an indicator series.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub(crate) enum IndicatorProjectionError {
    #[error(transparent)]
    Data(#[from] DataError),
    #[error(transparent)]
    RelativeStrengthIndex(#[from] RelativeStrengthIndexError),
}

#[cfg(test)]
mod tests {
    use candela_chart::time::TimeDomain;

    use crate::chart::{demo_market_series, market_series::project_market_bar_series};

    use super::*;

    #[test]
    fn preserves_source_time_domain_and_rsi_warmup_whitespace() {
        let source = demo_market_series::build_demo_market_series().unwrap();
        let market = project_market_bar_series(&source).unwrap();
        let rsi =
            project_relative_strength_index(market.ohlc_observations().observations(), 14).unwrap();

        assert_eq!(rsi.len(), market.ohlc_observations().len());
        assert_eq!(
            rsi.observations()
                .iter()
                .filter(|value| value.value_ref().is_some())
                .count(),
            16
        );
        assert!(
            rsi.observations()[..14]
                .iter()
                .all(|value| value.value_ref().is_none())
        );
        assert!(
            rsi.observations()[14..]
                .iter()
                .all(|value| value.value_ref().is_some())
        );
        assert_eq!(
            rsi.observations()
                .iter()
                .map(Observation::time)
                .collect::<Vec<_>>(),
            market
                .ohlc_observations()
                .observations()
                .iter()
                .map(Observation::time)
                .collect::<Vec<_>>()
        );
        assert_eq!(rsi.domain(), Some(TimeDomain::CalendarDate));
    }

    #[test]
    fn shorter_period_produces_values_without_shifting_timestamps() {
        let source = demo_market_series::build_demo_market_series().unwrap();
        let market = project_market_bar_series(&source).unwrap();
        let rsi =
            project_relative_strength_index(market.ohlc_observations().observations(), 3).unwrap();

        assert_eq!(rsi.len(), 30);
        assert_eq!(
            rsi.observations()
                .iter()
                .filter(|observation| observation.value_ref().is_some())
                .count(),
            27
        );
        assert_eq!(
            rsi.observations()[3].time(),
            market.ohlc_observations().observations()[3].time()
        );
    }

    #[test]
    fn rejects_zero_period() {
        let source = demo_market_series::build_demo_market_series().unwrap();
        let market = project_market_bar_series(&source).unwrap();

        assert_eq!(
            project_relative_strength_index(market.ohlc_observations().observations(), 0),
            Err(IndicatorProjectionError::RelativeStrengthIndex(
                RelativeStrengthIndexError::InvalidPeriod
            ))
        );
    }
}
