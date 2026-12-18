use anyhow::{Result, anyhow};
use candela_chart::{
    data::{LogicalIndex, SharedTimeDomain},
    formatting::{TimeAxisLabelFormatter, TimeLabelGranularity},
    layout::{ChartLayout, PaneLayout},
    render::{
        Color, GridBuilder, PaneGridTicks, PriceAxisSceneBuilder, PriceAxisSceneInput,
        PriceAxisSceneStyle, RenderScene, Stroke, TimeAxisSceneBuilder, TimeAxisSceneStyle,
    },
    scale::{
        PriceAxisLabel, PriceAxisLabelLayout, PriceCoordinate, PriceScale, PriceScaleMode,
        PriceScaleOptions, PriceScaleRange, PriceTickMarkBuilder, PriceTransform, ScreenCoordinate,
        TimeAxisLabel, TimeAxisLabelLayout, TimeScale, TimeTickCandidateGenerator,
        TimeTickMarkBuilder, TimeTickPoint, TimeTickWeight,
    },
};

const GRID_LAYER: i32 = 0;
const AXIS_LAYER: i32 = 20;
const AXIS_FONT_SIZE: f64 = 10.0;
const MIN_PRICE_TICK_SPACING: f64 = 42.0;
const MIN_TIME_TICK_SPACING: f64 = 84.0;
const MIN_RSI_TICK_SPACING: f64 = 24.0;

pub(crate) struct ChartAxesInput<'a> {
    pub(crate) layout: &'a ChartLayout,
    pub(crate) price_pane: &'a PaneLayout,
    pub(crate) rsi_pane: &'a PaneLayout,
    pub(crate) price_scale: PriceScale,
    pub(crate) rsi_price_range: Option<PriceScaleRange>,
    pub(crate) viewport: candela_chart::scale::HorizontalViewport,
    pub(crate) domain: &'a SharedTimeDomain,
}

pub(crate) fn append_chart_axes(
    scene: &mut RenderScene,
    input: ChartAxesInput<'_>,
    measure_text: &mut impl FnMut(&str, f64) -> Option<f64>,
) -> Result<()> {
    let ChartAxesInput {
        layout,
        price_pane,
        rsi_pane,
        price_scale,
        rsi_price_range,
        viewport,
        domain,
    } = input;
    let mut price_ticks_builder = PriceTickMarkBuilder::new();
    let price_ticks = price_ticks_builder
        .rebuild(
            &price_scale,
            &PriceTransform::normal(),
            0.01,
            MIN_PRICE_TICK_SPACING,
        )
        .map_err(|error| anyhow!(error))?
        .to_vec();

    let mut price_labels = price_ticks
        .iter()
        .map(|tick| {
            PriceAxisLabel::new(tick.coordinate(), 12.0, 12.0).map_err(|error| anyhow!(error))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut price_label_layout = PriceAxisLabelLayout::new();
    price_label_layout
        .layout(
            &mut price_labels,
            &price_scale,
            PriceCoordinate::new(price_scale.height() / 2.0).map_err(|error| anyhow!(error))?,
        )
        .map_err(|error| anyhow!(error))?;

    let price_texts = price_ticks
        .iter()
        .map(|tick| format!("{:.2}", tick.logical()))
        .collect::<Vec<_>>();
    let price_widths = price_texts
        .iter()
        .map(|text| {
            measure_text(text, AXIS_FONT_SIZE).unwrap_or(AXIS_FONT_SIZE * text.len() as f64 * 0.58)
        })
        .collect::<Vec<_>>();
    let axis_color = Color::rgba(125, 137, 153, 180);
    let text_color = Color::rgba(155, 166, 180, 255);
    let baseline =
        Stroke::new(Color::rgba(90, 102, 119, 150), 1.0).map_err(|error| anyhow!(error))?;
    let tick = Stroke::new(axis_color, 1.0).map_err(|error| anyhow!(error))?;
    if price_pane.price_axis().width() > 0.0 {
        let price_style =
            PriceAxisSceneStyle::new(baseline, tick, text_color, AXIS_FONT_SIZE, 4.0, 5.0)
                .map_err(|error| anyhow!(error))?;

        PriceAxisSceneBuilder::append(
            scene,
            PriceAxisSceneInput::new(
                price_pane,
                &price_ticks,
                &price_labels,
                &price_texts,
                &price_widths,
            ),
            price_style,
            AXIS_LAYER,
        )
        .map_err(|error| anyhow!(error))?;
    }

    let rsi_ticks = if let Some(range) = rsi_price_range {
        let rsi_scale = PriceScale::new(
            rsi_pane.plot().height(),
            range,
            PriceScaleOptions::new(PriceScaleMode::Normal),
        )
        .map_err(|error| anyhow!(error))?;
        let mut builder = PriceTickMarkBuilder::new();
        let marks = builder
            .rebuild(
                &rsi_scale,
                &PriceTransform::normal(),
                1.0,
                MIN_RSI_TICK_SPACING,
            )
            .map_err(|error| anyhow!(error))?
            .to_vec();
        let mut labels = marks
            .iter()
            .map(|mark| {
                PriceAxisLabel::new(mark.coordinate(), 12.0, 12.0).map_err(|error| anyhow!(error))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut label_layout = PriceAxisLabelLayout::new();
        label_layout
            .layout(
                &mut labels,
                &rsi_scale,
                PriceCoordinate::new(rsi_scale.height() / 2.0).map_err(|error| anyhow!(error))?,
            )
            .map_err(|error| anyhow!(error))?;
        let texts = marks
            .iter()
            .map(|mark| format!("{:.0}", mark.logical()))
            .collect::<Vec<_>>();
        let widths = texts
            .iter()
            .map(|text| {
                measure_text(text, AXIS_FONT_SIZE)
                    .unwrap_or(AXIS_FONT_SIZE * text.len() as f64 * 0.58)
            })
            .collect::<Vec<_>>();
        if rsi_pane.price_axis().width() > 0.0 {
            let style =
                PriceAxisSceneStyle::new(baseline, tick, text_color, AXIS_FONT_SIZE, 4.0, 5.0)
                    .map_err(|error| anyhow!(error))?;

            PriceAxisSceneBuilder::append(
                scene,
                PriceAxisSceneInput::new(rsi_pane, &marks, &labels, &texts, &widths),
                style,
                AXIS_LAYER,
            )
            .map_err(|error| anyhow!(error))?;
        }
        marks
    } else {
        Vec::new()
    };

    let time_scale = TimeScale::new(domain, &viewport).map_err(|error| anyhow!(error))?;
    let mut time_points = Vec::with_capacity(domain.len());
    for index in 0..domain.len() {
        let logical_index = LogicalIndex::new(index as i64);
        let Some(time) = domain.time_at(logical_index) else {
            continue;
        };
        let Some(coordinate) = time_scale
            .index_to_coordinate(logical_index)
            .map_err(|error| anyhow!(error))?
        else {
            continue;
        };
        time_points.push(
            TimeTickPoint::new(logical_index, time, coordinate).map_err(|error| anyhow!(error))?,
        );
    }

    let mut candidate_generator = TimeTickCandidateGenerator::new();
    let candidates = candidate_generator
        .rebuild(
            &time_points,
            Some("UTC"),
            ScreenCoordinate::new(0.0).map_err(|error| anyhow!(error))?,
            ScreenCoordinate::new(price_pane.plot().width()).map_err(|error| anyhow!(error))?,
        )
        .map_err(|error| anyhow!(error))?
        .to_vec();
    let mut time_tick_builder = TimeTickMarkBuilder::new();
    let time_ticks = time_tick_builder
        .rebuild(&candidates, MIN_TIME_TICK_SPACING, false)
        .map_err(|error| anyhow!(error))?
        .to_vec();

    let formatter = TimeAxisLabelFormatter::new().with_time_zone("UTC");
    let mut time_labels = Vec::with_capacity(time_ticks.len());
    let mut time_texts = Vec::with_capacity(time_ticks.len());
    for mark in &time_ticks {
        let granularity = match mark.weight() {
            TimeTickWeight::Year => TimeLabelGranularity::Year,
            TimeTickWeight::Month => TimeLabelGranularity::Month,
            TimeTickWeight::Week => TimeLabelGranularity::Week,
            TimeTickWeight::Day => TimeLabelGranularity::Day,
            TimeTickWeight::Intraday => TimeLabelGranularity::Intraday,
            TimeTickWeight::Minor => TimeLabelGranularity::Minor,
        };
        let text = formatter
            .format(mark.time(), granularity)
            .map_err(|error| anyhow!(error))?;
        let width = measure_text(&text, AXIS_FONT_SIZE)
            .unwrap_or(AXIS_FONT_SIZE * text.len() as f64 * 0.58);
        time_labels.push(
            TimeAxisLabel::new(mark.index(), mark.coordinate(), width, mark.weight())
                .map_err(|error| anyhow!(error))?,
        );
        time_texts.push(text);
    }
    let mut time_label_layout = TimeAxisLabelLayout::new();
    time_label_layout
        .layout(&mut time_labels, price_pane.plot().width(), 8.0)
        .map_err(|error| anyhow!(error))?;

    let time_style = TimeAxisSceneStyle::new(baseline, tick, text_color, AXIS_FONT_SIZE, 4.0, 6.0)
        .map_err(|error| anyhow!(error))?;

    let price_grid = price_ticks
        .iter()
        .map(|mark| mark.coordinate())
        .collect::<Vec<_>>();
    let time_grid = time_ticks
        .iter()
        .map(|mark| mark.coordinate())
        .collect::<Vec<_>>();
    let rsi_grid = rsi_ticks
        .iter()
        .map(|mark| mark.coordinate())
        .collect::<Vec<_>>();
    let pane_grid = [
        PaneGridTicks::new(price_pane.id(), price_grid, time_grid.clone()),
        PaneGridTicks::new(rsi_pane.id(), rsi_grid, time_grid),
    ];
    let grid_stroke =
        Stroke::new(Color::rgba(100, 112, 128, 42), 1.0).map_err(|error| anyhow!(error))?;
    GridBuilder::append(scene, layout, &pane_grid, grid_stroke, GRID_LAYER)
        .map_err(|error| anyhow!(error))?;
    if layout.time_axis().height() > 0.0 {
        TimeAxisSceneBuilder::append(
            scene,
            layout,
            &time_ticks,
            &time_labels,
            &time_texts,
            time_style,
            AXIS_LAYER,
        )
        .map_err(|error| anyhow!(error))?;
    }
    Ok(())
}
