//! App-side construction of the active crosshair's shared time-axis label.

use candela_chart::{
    interaction::CrosshairLocation,
    layout::ChartLayout,
    render::{Color, RenderScene, TimeAxisMarker, TimeAxisMarkerSceneBuilder, TimeAxisMarkerStyle},
    scale::{HorizontalViewport, LogicalCoordinate},
    time::TimePoint,
};

const LAYER: i32 = 110;
const FONT_SIZE: f64 = 11.0;
const HORIZONTAL_PADDING: f64 = 4.0;
const VERTICAL_PADDING: f64 = 2.0;
const LABEL_HEIGHT: f64 = 15.0;
const LABEL_FILL: Color = Color::rgba(71, 85, 105, 255);
const TEXT_COLOR: Color = Color::rgba(255, 255, 255, 255);

fn format_time_point(time: TimePoint) -> String {
    match time {
        TimePoint::CalendarDate(date) => date.to_string(),
        TimePoint::UtcTimestamp(timestamp) => timestamp.to_string(),
    }
}

/// Appends the exact shared-domain time as a fixed time-axis label.
pub(crate) fn append(
    scene: &mut RenderScene,
    layout: &ChartLayout,
    location: CrosshairLocation,
    viewport: &HorizontalViewport,
    measure_text: &mut impl FnMut(&str, f64) -> Option<f64>,
) {
    let Ok(logical) = LogicalCoordinate::from_index(location.horizontal().logical_index()) else {
        return;
    };
    let Ok(coordinate) = viewport.transform().logical_to_screen(logical) else {
        return;
    };
    let text = format_time_point(location.horizontal().time());
    let Some(text_width) =
        measure_text(&text, FONT_SIZE).filter(|width| width.is_finite() && *width > 0.0)
    else {
        return;
    };
    let Ok(style) = TimeAxisMarkerStyle::new(
        None,
        LABEL_FILL,
        None,
        TEXT_COLOR,
        FONT_SIZE,
        HORIZONTAL_PADDING,
        VERTICAL_PADDING,
    ) else {
        return;
    };
    let Ok(marker) = TimeAxisMarker::new(coordinate, text, text_width, LABEL_HEIGHT, style) else {
        return;
    };
    let _ = TimeAxisMarkerSceneBuilder::append(scene, layout, &[marker], LAYER);
}

#[cfg(test)]
mod tests {
    use super::format_time_point;
    use candela_chart::time::{CalendarDate, TimePoint, UtcTimestamp};

    #[test]
    fn formats_date_and_timestamp_without_locale_or_timezone_inference() {
        let date = CalendarDate::new(2026, 12, 15).unwrap();
        let timestamp = UtcTimestamp::from_unix_milliseconds(1_765_780_800_000).unwrap();
        assert_eq!(
            format_time_point(TimePoint::CalendarDate(date)),
            "2026-12-15"
        );
        assert!(format_time_point(TimePoint::UtcTimestamp(timestamp)).ends_with('Z'));
    }

    #[test]
    fn appends_exact_domain_time_label_on_the_shared_time_axis_layer() {
        use super::*;
        use candela_chart::{
            data::{LogicalIndex, SharedTimeDomain},
            interaction::CrosshairPosition,
            layout::{ChartLayout, LayoutOptions, PaneId, PaneSpec},
            render::Primitive,
            scale::HorizontalViewport,
            time::{CalendarDate, TimePoint},
            values::FiniteValue,
        };
        let date = CalendarDate::new(2026, 12, 15).unwrap();
        let domain = SharedTimeDomain::from_time_points([TimePoint::CalendarDate(date)]).unwrap();
        let horizontal = CrosshairPosition::at(LogicalIndex::new(0), &domain).unwrap();
        let location = CrosshairLocation::new(horizontal, FiniteValue::new(55.0).unwrap());
        let layout = ChartLayout::compute(
            648.0,
            324.0,
            &[PaneSpec::new(PaneId::new(1), 1.0, 0.0).unwrap()],
            LayoutOptions::new(48.0, 24.0, 0.0).unwrap(),
        )
        .unwrap();
        let viewport = HorizontalViewport::new(576.0, 8.0, 0.0, LogicalIndex::new(7)).unwrap();
        let mut scene = RenderScene::new();
        append(&mut scene, &layout, location, &viewport, &mut |text, _| {
            Some(text.len() as f64 * 6.0)
        });
        assert!(scene.commands().iter().any(|command| {
            command.layer() == LAYER
                && matches!(command.primitive(), Primitive::Text { content, .. } if content == "2026-12-15")
        }));
    }
}
