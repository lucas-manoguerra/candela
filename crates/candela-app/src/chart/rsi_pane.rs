//! Renderer-neutral scene composition for the RSI indicator pane.

use candela_chart::{
    data::{DataError, LogicalIndex, SeriesIndexMap},
    layout::PaneLayout,
    render::{
        Color, LineSceneBuilder, LineSceneError, LineStyle, Point, Primitive, RenderScene,
        SceneError, Stroke, StrokePattern,
    },
    scale::{
        HorizontalScaleTransform, LogicalCoordinate, PriceScale, PriceScaleError, PriceScaleMode,
        PriceScaleOptions, PriceScaleRange, PriceTransform, ScaleError,
    },
};
use thiserror::Error;

use super::{indicator_series::project_relative_strength_index, market_series::MarketChartSeries};

const RSI_PERIOD: usize = 14;
const GUIDE_LEVELS: [f64; 2] = [30.0, 70.0];

/// Appends RSI geometry; callers discard the destination scene if composition fails.
pub(crate) fn append(
    destination: &mut RenderScene,
    pane: &PaneLayout,
    market: &MarketChartSeries,
    horizontal: HorizontalScaleTransform,
    crosshair_index: Option<LogicalIndex>,
) -> Result<(), RsiPaneError> {
    let series = project_relative_strength_index(market, RSI_PERIOD)?;
    let index_map = SeriesIndexMap::new(&series, market.shared_time_domain())?;
    let range = PriceScaleRange::new(0.0, 100.0)?;
    let scale = PriceScale::new(
        pane.plot().height(),
        range,
        PriceScaleOptions::new(PriceScaleMode::Normal),
    )?;

    append_guides(destination, pane, &scale)?;

    let line_stroke = Stroke::new(Color::rgba(129, 140, 248, 255), 1.5)?;
    LineSceneBuilder::append(
        destination,
        pane,
        &series,
        &index_map,
        horizontal,
        &scale,
        &PriceTransform::normal(),
        LineStyle::new(line_stroke),
        2,
    )?;

    if let Some(index) = crosshair_index {
        append_crosshair(destination, pane, index, horizontal)?;
    }

    Ok(())
}

fn append_guides(
    scene: &mut RenderScene,
    pane: &PaneLayout,
    scale: &PriceScale,
) -> Result<(), RsiPaneError> {
    let plot = pane.plot();
    let axis = pane.price_axis();
    let guide_stroke =
        Stroke::with_pattern(Color::rgba(148, 163, 184, 90), 1.0, StrokePattern::Dashed)?;

    for level in GUIDE_LEVELS {
        let coordinate = scale.price_to_coordinate(level, &PriceTransform::normal())?;
        let y = plot.y() + coordinate.get();
        let from = Point::new(plot.x(), y)?;
        let to = Point::new(plot.x() + plot.width(), y)?;
        scene.push(
            0,
            Primitive::Line {
                from,
                to,
                stroke: guide_stroke,
            },
        )?;

        let origin = Point::new(axis.x() + 5.0, y - 5.0)?;
        scene.push(
            3,
            Primitive::Text {
                origin,
                content: format!("{level:.0}"),
                size: 10.0,
                color: Color::rgba(148, 163, 184, 220),
            },
        )?;
    }

    let origin = Point::new(plot.x() + 6.0, plot.y() + 14.0)?;
    scene.push(
        3,
        Primitive::Text {
            origin,
            content: "RSI 14".to_owned(),
            size: 11.0,
            color: Color::rgba(165, 180, 252, 255),
        },
    )?;
    Ok(())
}

fn append_crosshair(
    scene: &mut RenderScene,
    pane: &PaneLayout,
    logical_index: LogicalIndex,
    horizontal: HorizontalScaleTransform,
) -> Result<(), RsiPaneError> {
    let logical = LogicalCoordinate::from_index(logical_index)?;
    let x = horizontal.logical_to_screen(logical)?.get();
    let plot = pane.plot();
    let from = Point::new(plot.x() + x, plot.y())?;
    let to = Point::new(plot.x() + x, plot.y() + plot.height())?;
    let stroke = Stroke::new(Color::rgba(148, 163, 184, 180), 1.0)?;
    scene.push(100, Primitive::Line { from, to, stroke })?;
    Ok(())
}

#[derive(Debug, Error)]
pub(crate) enum RsiPaneError {
    #[error(transparent)]
    Projection(#[from] super::indicator_series::IndicatorProjectionError),
    #[error(transparent)]
    Data(#[from] DataError),
    #[error(transparent)]
    PriceScale(#[from] PriceScaleError),
    #[error(transparent)]
    Scale(#[from] ScaleError),
    #[error(transparent)]
    Scene(#[from] SceneError),
    #[error(transparent)]
    Line(#[from] LineSceneError),
}
