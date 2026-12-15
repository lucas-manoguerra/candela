//! App-side construction of the active crosshair's price-axis label.

use candela_chart::{
    interaction::CrosshairLocation,
    layout::PaneLayout,
    render::{
        Color, PriceAxisMarker, PriceAxisMarkerSceneBuilder, PriceAxisMarkerStyle, RenderScene,
    },
    scale::{PriceScale, PriceTransform},
};

const LAYER: i32 = 110;
const FONT_SIZE: f64 = 11.0;
const HORIZONTAL_PADDING: f64 = 4.0;
const LABEL_HEIGHT: f64 = 15.0;
const LABEL_FILL: Color = Color::rgba(71, 85, 105, 255);
const TEXT_COLOR: Color = Color::rgba(255, 255, 255, 255);

/// Appends the active raw price as a fixed axis label; the pane line is owned by the crosshair scene.
pub(crate) fn append(
    scene: &mut RenderScene,
    pane: &PaneLayout,
    location: CrosshairLocation,
    price_scale: &PriceScale,
    measure_text: &mut impl FnMut(&str, f64) -> Option<f64>,
) {
    let Ok(coordinate) =
        price_scale.price_to_coordinate(location.price().get(), &PriceTransform::normal())
    else {
        return;
    };
    let text = format!("{:.2}", location.price().get());
    let Some(text_width) =
        measure_text(&text, FONT_SIZE).filter(|width| width.is_finite() && *width > 0.0)
    else {
        return;
    };
    let Ok(style) = PriceAxisMarkerStyle::new(
        None,
        LABEL_FILL,
        None,
        TEXT_COLOR,
        FONT_SIZE,
        HORIZONTAL_PADDING,
    ) else {
        return;
    };
    let Ok(marker) = PriceAxisMarker::new(coordinate, text, text_width, LABEL_HEIGHT, style) else {
        return;
    };
    let _ = PriceAxisMarkerSceneBuilder::append(scene, pane, &[marker], LAYER);
}

#[cfg(test)]
mod tests {
    #[test]
    fn formats_price_with_two_fractional_digits() {
        assert_eq!(format!("{:.2}", 123.4), "123.40");
        assert_eq!(format!("{:.2}", 123.456), "123.46");
    }

    #[test]
    fn appends_measured_price_label_on_the_price_axis_layer() {
        use super::*;
        use candela_chart::{
            data::{LogicalIndex, SharedTimeDomain},
            interaction::CrosshairPosition,
            layout::{ChartLayout, LayoutOptions, PaneId, PaneSpec},
            render::Primitive,
            scale::{PriceScaleMode, PriceScaleOptions, PriceScaleRange},
            time::{CalendarDate, TimePoint},
            values::FiniteValue,
        };
        let domain = SharedTimeDomain::from_time_points([TimePoint::CalendarDate(
            CalendarDate::new(2026, 12, 15).unwrap(),
        )])
        .unwrap();
        let horizontal = CrosshairPosition::at(LogicalIndex::new(0), &domain).unwrap();
        let location = CrosshairLocation::new(horizontal, FiniteValue::new(55.0).unwrap());
        let layout = ChartLayout::compute(
            648.0,
            324.0,
            &[PaneSpec::new(PaneId::new(1), 1.0, 0.0).unwrap()],
            LayoutOptions::new(48.0, 24.0, 0.0).unwrap(),
        )
        .unwrap();
        let pane = &layout.panes()[0];
        let scale = PriceScale::new(
            pane.plot().height(),
            PriceScaleRange::new(35.0, 75.0).unwrap(),
            PriceScaleOptions::new(PriceScaleMode::Normal),
        )
        .unwrap();
        let mut scene = RenderScene::new();
        append(&mut scene, pane, location, &scale, &mut |text, _| {
            Some(text.len() as f64 * 6.0)
        });
        assert!(scene.commands().iter().any(|command| {
            command.layer() == LAYER
                && matches!(command.primitive(), Primitive::Text { content, .. } if content == "55.00")
        }));
    }
}
