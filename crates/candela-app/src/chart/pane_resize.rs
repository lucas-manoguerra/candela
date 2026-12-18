//! Pure pane-resize calculations shared by chart input and layout integration.

use candela_chart::layout::PaneSpec;
use thiserror::Error;

const MIN_WEIGHT_FRACTION: f64 = 1.0e-6;

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaneResizeError {
    #[error("pane resize delta must be finite")]
    NonFiniteDelta,
    #[error("pane heights must be finite and respect their minimums")]
    InvalidPaneHeights,
    #[error("adjacent panes have no flexible height to redistribute")]
    NoFlexibleHeight,
    #[error("pane weights cannot be redistributed safely")]
    InvalidWeights,
}

/// Calculates updated constraints for two adjacent panes while preserving their
/// combined allocation weight, identities, and minimum heights.
///
/// Positive delta_y moves the divider down: the upper pane grows and the lower
/// pane shrinks. Heights are the current layout's pane bounds, keeping this
/// calculation independent of renderer coordinates and GPUI events.
pub(crate) fn resize_adjacent_panes(
    upper: PaneSpec,
    lower: PaneSpec,
    upper_height: f64,
    lower_height: f64,
    delta_y: f64,
) -> Result<(PaneSpec, PaneSpec), PaneResizeError> {
    if !delta_y.is_finite() {
        return Err(PaneResizeError::NonFiniteDelta);
    }
    if !upper_height.is_finite()
        || !lower_height.is_finite()
        || upper_height < upper.min_height()
        || lower_height < lower.min_height()
    {
        return Err(PaneResizeError::InvalidPaneHeights);
    }

    let upper_flexible = upper_height - upper.min_height();
    let lower_flexible = lower_height - lower.min_height();
    let total_flexible = upper_flexible + lower_flexible;
    if !total_flexible.is_finite() || total_flexible <= 0.0 {
        return Err(PaneResizeError::NoFlexibleHeight);
    }

    let total_weight = upper.weight() + lower.weight();
    if !total_weight.is_finite() || total_weight <= 0.0 {
        return Err(PaneResizeError::InvalidWeights);
    }

    let minimum_flexible = total_flexible * MIN_WEIGHT_FRACTION;
    let maximum_upper_flexible = total_flexible - minimum_flexible;
    let next_upper_flexible =
        (upper_flexible + delta_y).clamp(minimum_flexible, maximum_upper_flexible);
    let upper_weight = total_weight * (next_upper_flexible / total_flexible);
    let lower_weight = total_weight - upper_weight;
    if !upper_weight.is_finite()
        || !lower_weight.is_finite()
        || upper_weight <= 0.0
        || lower_weight <= 0.0
    {
        return Err(PaneResizeError::InvalidWeights);
    }

    let resized_upper = PaneSpec::new(upper.id(), upper_weight, upper.min_height())
        .map_err(|_| PaneResizeError::InvalidWeights)?;
    let resized_lower = PaneSpec::new(lower.id(), lower_weight, lower.min_height())
        .map_err(|_| PaneResizeError::InvalidWeights)?;
    Ok((resized_upper, resized_lower))
}

#[cfg(test)]
mod tests {
    use candela_chart::layout::PaneId;

    use super::*;

    fn pane(id: u64, weight: f64, min_height: f64) -> PaneSpec {
        PaneSpec::new(PaneId::new(id), weight, min_height).unwrap()
    }

    #[test]
    fn divider_drag_redistributes_only_the_adjacent_panes_weight() {
        let upper = pane(1, 3.0, 80.0);
        let lower = pane(2, 1.0, 48.0);
        let (next_upper, next_lower) =
            resize_adjacent_panes(upper, lower, 344.0, 136.0, 40.0).unwrap();

        assert_eq!(next_upper.id(), upper.id());
        assert_eq!(next_lower.id(), lower.id());
        assert_eq!(next_upper.min_height(), upper.min_height());
        assert_eq!(next_lower.min_height(), lower.min_height());
        assert!((next_upper.weight() + next_lower.weight() - 4.0).abs() < 1.0e-10);
        assert!(next_upper.weight() > upper.weight());
        assert!(next_lower.weight() < lower.weight());
    }

    #[test]
    fn divider_drag_clamps_at_both_minimum_heights() {
        let upper = pane(1, 1.0, 80.0);
        let lower = pane(2, 1.0, 48.0);
        let (upper_min, lower_max) =
            resize_adjacent_panes(upper, lower, 200.0, 200.0, 10_000.0).unwrap();
        assert!(lower_max.weight() > 0.0);
        assert!(upper_min.weight() > 0.0);

        let (upper_max, lower_min) =
            resize_adjacent_panes(upper, lower, 200.0, 200.0, -10_000.0).unwrap();
        assert!(upper_max.weight() > 0.0);
        assert!(lower_min.weight() > 0.0);
    }

    #[test]
    fn invalid_drag_inputs_are_rejected_without_mutating_specs() {
        let upper = pane(1, 3.0, 80.0);
        let lower = pane(2, 1.0, 48.0);
        assert_eq!(
            resize_adjacent_panes(upper, lower, 300.0, 180.0, f64::NAN),
            Err(PaneResizeError::NonFiniteDelta)
        );
        assert_eq!(
            resize_adjacent_panes(upper, lower, 79.0, 180.0, 10.0),
            Err(PaneResizeError::InvalidPaneHeights)
        );
        assert_eq!(
            resize_adjacent_panes(upper, lower, 80.0, 48.0, 10.0),
            Err(PaneResizeError::NoFlexibleHeight)
        );
        assert_eq!(upper.weight(), 3.0);
        assert_eq!(lower.weight(), 1.0);
    }
}
