//! GPUI translation for renderer-neutral chart scenes.
//!
//! Coordinates and stroke dimensions remain in logical pixels. Commands are
//! painted in their supplied order; this adapter never sorts a scene.

use anyhow::{Result, anyhow};
use candela_chart::render::{Color, Point, Primitive, Rect, RenderScene, SceneCommand, Stroke};
use gpui::{
    App, Bounds, ContentMask, Hsla, IntoElement, PathBuilder, Pixels, Point as GpuiPoint, Rgba,
    ShapedLine, SharedString, StrokeOptions, Styled, TextAlign, TextRun, Window, canvas, point, px,
};

/// Paint a chart scene in a full-size GPUI canvas.
///
/// Scene coordinates are relative to the canvas origin. Drawing is clipped to
/// the canvas bounds; the scene contract has no per-command clip primitive.
/// Text uses GPUI's system UI font, left alignment, and a line height equal to
/// 1.2 times its scene size. The scene contract does not define font family,
/// weight, shaping, or alignment.
pub(crate) fn render_scene(
    build_scene: impl Fn(Bounds<Pixels>, &mut Window, &mut App) -> RenderScene + 'static,
) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| build_scene(bounds, window, cx),
        move |bounds, scene, window, cx| {
            let clip = ContentMask { bounds };
            let result = window.with_content_mask(Some(clip), |window| {
                paint_scene(&scene, bounds.origin, window, cx)
            });
            if let Err(error) = result {
                tracing::error!(%error, "Could not paint chart scene");
            }
        },
    )
    .size_full()
}

fn paint_scene(
    scene: &RenderScene,
    origin: GpuiPoint<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Result<()> {
    // Do not sort here: RenderScene insertion order is the painter's contract.
    for command in scene.commands() {
        paint_command(command, origin, window, cx)?;
    }
    Ok(())
}

// A primitive contributes at most a fill path followed by its stroke path.
struct PreparedPaths {
    first: Option<(PathBuilder, Color)>,
    second: Option<(PathBuilder, Color)>,
}

impl PreparedPaths {
    fn new(first: Option<(PathBuilder, Color)>, second: Option<(PathBuilder, Color)>) -> Self {
        Self { first, second }
    }

    fn single(builder: PathBuilder, color: Color) -> Self {
        Self::new(Some((builder, color)), None)
    }

    fn into_paths(self) -> impl Iterator<Item = (PathBuilder, Color)> {
        [self.first, self.second].into_iter().flatten()
    }
}

fn prepare_paths(command: &SceneCommand, origin: GpuiPoint<Pixels>) -> Option<PreparedPaths> {
    match command.primitive() {
        Primitive::Rectangle {
            bounds,
            fill,
            stroke,
        } => {
            let fill_path = fill.map(|color| (rectangle_path(*bounds, origin), color));
            let stroke_path = stroke.map(|stroke| {
                (
                    apply_stroke(rectangle_path(*bounds, origin), stroke),
                    stroke.color(),
                )
            });
            Some(PreparedPaths::new(fill_path, stroke_path))
        }
        Primitive::Line { from, to, stroke } => {
            let mut builder = PathBuilder::stroke(px(stroke.width() as f32));
            builder.move_to(to_gpui_point(*from, origin));
            builder.line_to(to_gpui_point(*to, origin));
            Some(PreparedPaths::single(
                apply_stroke(builder, *stroke),
                stroke.color(),
            ))
        }
        Primitive::Polyline { points, stroke } => {
            let mut builder = PathBuilder::stroke(px(stroke.width() as f32));
            if let Some(first) = points.first() {
                builder.move_to(to_gpui_point(*first, origin));
                for point in &points[1..] {
                    builder.line_to(to_gpui_point(*point, origin));
                }
            }
            Some(PreparedPaths::single(
                apply_stroke(builder, *stroke),
                stroke.color(),
            ))
        }
        Primitive::Polygon {
            points,
            fill,
            stroke,
        } => Some(polygon_paths(points, origin, *fill, *stroke)),
        Primitive::Circle {
            center,
            radius,
            fill,
            stroke,
        } => {
            let fill_path = fill.map(|color| {
                (
                    circle_path(*center, *radius, origin, PathBuilder::fill()),
                    color,
                )
            });
            let stroke_path = stroke.map(|stroke| {
                let builder = circle_path(
                    *center,
                    *radius,
                    origin,
                    PathBuilder::stroke(px(stroke.width() as f32)),
                );
                (apply_stroke(builder, stroke), stroke.color())
            });
            Some(PreparedPaths::new(fill_path, stroke_path))
        }
        Primitive::Text { .. } => None,
    }
}

fn paint_command(
    command: &SceneCommand,
    canvas_origin: GpuiPoint<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Result<()> {
    if let Primitive::Text {
        origin: text_origin,
        content,
        size,
        color,
    } = command.primitive()
    {
        return paint_text(
            *text_origin,
            content,
            *size,
            *color,
            canvas_origin,
            window,
            cx,
        );
    }

    let Some(paths) = prepare_paths(command, canvas_origin) else {
        return Err(anyhow!("chart shape did not produce prepared paths"));
    };
    for (builder, color) in paths.into_paths() {
        paint_path(builder, color, window)?;
    }
    Ok(())
}
fn apply_stroke(builder: PathBuilder, stroke: Stroke) -> PathBuilder {
    let builder = builder.with_style(gpui::PathStyle::Stroke(StrokeOptions {
        line_width: stroke.width() as f32,
        ..StrokeOptions::default()
    }));
    match gpui_dash_pattern(stroke) {
        Some([dash, gap]) => builder.dash_array(&[dash, gap]),
        None => builder,
    }
}

fn gpui_dash_pattern(stroke: Stroke) -> Option<[Pixels; 2]> {
    stroke
        .dash_pattern()
        .map(|[dash, gap]| [px(dash as f32), px(gap as f32)])
}
fn rectangle_path(bounds: Rect, origin: GpuiPoint<Pixels>) -> PathBuilder {
    let top_left = to_gpui_point(bounds.origin(), origin);
    let top_right = point(top_left.x + px(bounds.width() as f32), top_left.y);
    let bottom_right = point(top_right.x, top_left.y + px(bounds.height() as f32));
    let bottom_left = point(top_left.x, bottom_right.y);
    let mut builder = PathBuilder::fill();
    builder.move_to(top_left);
    builder.line_to(top_right);
    builder.line_to(bottom_right);
    builder.line_to(bottom_left);
    builder.close();
    builder
}

fn polygon_paths(
    points: &[Point],
    origin: GpuiPoint<Pixels>,
    fill: Option<Color>,
    stroke: Option<Stroke>,
) -> PreparedPaths {
    let mut fill_builder = fill.map(|_| PathBuilder::fill());
    let mut stroke_builder = stroke.map(|stroke| PathBuilder::stroke(px(stroke.width() as f32)));

    if let Some(first) = points.first() {
        let first = to_gpui_point(*first, origin);
        if let Some(builder) = &mut fill_builder {
            builder.move_to(first);
        }
        if let Some(builder) = &mut stroke_builder {
            builder.move_to(first);
        }

        for point in &points[1..] {
            let point = to_gpui_point(*point, origin);
            if let Some(builder) = &mut fill_builder {
                builder.line_to(point);
            }
            if let Some(builder) = &mut stroke_builder {
                builder.line_to(point);
            }
        }

        if let Some(builder) = &mut fill_builder {
            builder.close();
        }
        if let Some(builder) = &mut stroke_builder {
            builder.close();
        }
    }

    let fill_path = fill_builder.zip(fill);
    let stroke_path = stroke_builder
        .zip(stroke)
        .map(|(builder, stroke)| (apply_stroke(builder, stroke), stroke.color()));
    PreparedPaths::new(fill_path, stroke_path)
}

fn circle_path(
    center: Point,
    radius: f64,
    origin: GpuiPoint<Pixels>,
    mut builder: PathBuilder,
) -> PathBuilder {
    let center = to_gpui_point(center, origin);
    let radius = px(radius as f32);
    let right = point(center.x + radius, center.y);
    let left = point(center.x - radius, center.y);
    builder.move_to(right);
    builder.arc_to(point(radius, radius), px(0.), false, true, left);
    builder.arc_to(point(radius, radius), px(0.), false, true, right);
    builder.close();
    builder
}

fn paint_path(builder: PathBuilder, color: Color, window: &mut Window) -> Result<()> {
    let path = builder
        .build()
        .map_err(|_| anyhow!("GPUI could not build a chart primitive path"))?;
    window.paint_path(path, to_gpui_color(color));
    Ok(())
}

/// Measures text with the same GPUI shaping system used by the scene painter.
pub(crate) fn measure_text_width(content: &str, size: f64, window: &mut Window) -> Result<f64> {
    validate_text_content(content)?;
    if !size.is_finite() || size <= 0.0 {
        return Err(anyhow!(
            "chart text size must be finite and greater than zero"
        ));
    }
    let text = SharedString::from(content.to_owned());
    let run = TextRun {
        len: content.len(),
        ..TextRun::default()
    };
    let line = window
        .text_system()
        .shape_line(text, px(size as f32), &[run], None);
    Ok(f64::from(f32::from(line.width())))
}

fn validate_text_content(content: &str) -> Result<()> {
    if content.contains('\n') || content.contains('\r') {
        return Err(anyhow!(
            "chart text with embedded line breaks is not supported by the first-pass renderer"
        ));
    }
    Ok(())
}

fn paint_text(
    text_origin: Point,
    content: &str,
    size: f64,
    color: Color,
    canvas_origin: GpuiPoint<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Result<()> {
    validate_text_content(content)?;
    let text = SharedString::from(content.to_owned());
    let run = TextRun {
        len: content.len(),
        color: Hsla::from(to_gpui_color(color)),
        ..TextRun::default()
    };
    let line: ShapedLine = window
        .text_system()
        .shape_line(text, px(size as f32), &[run], None);
    line.paint(
        to_gpui_point(text_origin, canvas_origin),
        px((size * 1.2) as f32),
        TextAlign::Left,
        None,
        window,
        cx,
    )
    .map_err(|_| anyhow!("GPUI failed to paint a shaped chart text line"))
}

fn to_gpui_point(chart_point: Point, origin: GpuiPoint<Pixels>) -> GpuiPoint<Pixels> {
    point(
        origin.x + px(chart_point.x() as f32),
        origin.y + px(chart_point.y() as f32),
    )
}

fn to_gpui_color(color: Color) -> Rgba {
    Rgba {
        r: f32::from(color.red()) / 255.0,
        g: f32::from(color.green()) / 255.0,
        b: f32::from(color.blue()) / 255.0,
        a: f32::from(color.alpha()) / 255.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candela_chart::render::StrokePattern;

    fn command(primitive: Primitive) -> SceneCommand {
        let mut scene = RenderScene::new();
        scene.push(0, primitive).unwrap();
        scene.commands()[0].clone()
    }

    fn point_pair() -> (Point, Point, Point) {
        (
            Point::new(1.0, 2.0).unwrap(),
            Point::new(8.0, 9.0).unwrap(),
            Point::new(4.0, 12.0).unwrap(),
        )
    }

    #[test]
    fn prepares_every_public_primitive_variant() {
        let (a, b, c) = point_pair();
        let color = Color::rgba(10, 20, 30, 255);
        let stroke = Stroke::new(color, 2.0).unwrap();
        let origin = point(px(3.0), px(5.0));

        let cases = [
            (
                Primitive::Rectangle {
                    bounds: Rect::new(a, 10.0, 6.0).unwrap(),
                    fill: Some(color),
                    stroke: Some(stroke),
                },
                2,
            ),
            (
                Primitive::Line {
                    from: a,
                    to: b,
                    stroke,
                },
                1,
            ),
            (
                Primitive::Polyline {
                    points: vec![a, b],
                    stroke,
                },
                1,
            ),
            (
                Primitive::Polygon {
                    points: vec![a, b, c],
                    fill: Some(color),
                    stroke: Some(stroke),
                },
                2,
            ),
            (
                Primitive::Circle {
                    center: a,
                    radius: 3.0,
                    fill: Some(color),
                    stroke: Some(stroke),
                },
                2,
            ),
        ];

        for (primitive, expected_paths) in cases {
            let paths = prepare_paths(&command(primitive), origin)
                .expect("shape primitive produces prepared paths");
            let mut path_count = 0;
            for (builder, _) in paths.into_paths() {
                builder.build().unwrap();
                path_count += 1;
            }
            assert_eq!(path_count, expected_paths);
        }

        let text = command(Primitive::Text {
            origin: a,
            content: "label".into(),
            size: 12.0,
            color,
        });
        assert!(prepare_paths(&text, origin).is_none());
    }

    #[test]
    fn gpui_path_builders_accept_all_shape_geometries() {
        let origin = point(px(3.0), px(5.0));
        let (a, b, c) = point_pair();

        rectangle_path(Rect::new(a, 10.0, 6.0).unwrap(), origin)
            .build()
            .unwrap();
        circle_path(a, 3.0, origin, PathBuilder::fill())
            .build()
            .unwrap();

        let mut line = PathBuilder::stroke(px(1.0));
        line.move_to(to_gpui_point(a, origin));
        line.line_to(to_gpui_point(b, origin));
        line.build().unwrap();

        let mut polyline = PathBuilder::stroke(px(1.0));
        polyline.move_to(to_gpui_point(a, origin));
        polyline.line_to(to_gpui_point(b, origin));
        polyline.line_to(to_gpui_point(c, origin));
        polyline.build().unwrap();

        let polygon = polygon_paths(
            &[a, b, c],
            origin,
            Some(Color::rgba(10, 20, 30, 255)),
            Some(Stroke::new(Color::rgba(40, 50, 60, 255), 1.0).unwrap()),
        );
        for (builder, _) in polygon.into_paths() {
            builder.build().unwrap();
        }
    }

    #[test]
    fn prepared_paths_use_fixed_capacity_and_preserve_path_order() {
        let fill_color = Color::rgba(10, 20, 30, 255);
        let stroke_color = Color::rgba(40, 50, 60, 255);
        let first = PathBuilder::fill();
        let second = PathBuilder::stroke(px(1.0));
        let paths = PreparedPaths::new(Some((first, fill_color)), Some((second, stroke_color)));

        let mut prepared = paths.into_paths();
        assert_eq!(prepared.next().map(|(_, color)| color), Some(fill_color));
        assert_eq!(prepared.next().map(|(_, color)| color), Some(stroke_color));
        assert!(prepared.next().is_none());
        assert_eq!(PreparedPaths::new(None, None).into_paths().count(), 0);
        assert_eq!(
            PreparedPaths::single(PathBuilder::fill(), fill_color)
                .into_paths()
                .count(),
            1
        );
    }

    #[test]
    fn prepare_paths_supports_optional_fill_and_stroke_independently() {
        let (origin_point, _, _) = point_pair();
        let bounds = Rect::new(origin_point, 10.0, 6.0).unwrap();
        let fill = Color::rgba(10, 20, 30, 255);
        let stroke = Stroke::new(Color::rgba(40, 50, 60, 255), 1.0).unwrap();

        let cases = [(Some(fill), None, 1), (None, Some(stroke), 1)];

        for (fill, stroke, expected_paths) in cases {
            let command = command(Primitive::Rectangle {
                bounds,
                fill,
                stroke,
            });
            let paths = prepare_paths(&command, point(px(0.0), px(0.0)))
                .expect("rectangle produces a path collection");
            assert_eq!(paths.into_paths().count(), expected_paths);
        }
    }

    #[test]
    fn polygon_paths_handle_empty_and_populated_geometry() {
        let origin = point(px(0.0), px(0.0));
        let fill = Color::rgba(10, 20, 30, 255);
        let stroke = Stroke::new(Color::rgba(40, 50, 60, 255), 1.0).unwrap();

        let empty = polygon_paths(&[], origin, Some(fill), Some(stroke));
        assert_eq!(empty.into_paths().count(), 2);

        let (a, b, c) = point_pair();
        let populated = polygon_paths(&[a, b, c], origin, Some(fill), Some(stroke));
        for (builder, _) in populated.into_paths() {
            builder.build().unwrap();
        }
    }

    #[test]
    fn first_pass_text_contract_rejects_embedded_line_breaks() {
        assert!(validate_text_content("single line").is_ok());
        assert!(validate_text_content("first\nsecond").is_err());
        assert!(validate_text_content("first\rsecond").is_err());
    }

    #[test]
    fn converts_straight_srgba_without_premultiplying_alpha() {
        let color = to_gpui_color(Color::rgba(128, 64, 32, 96));
        assert!((color.r - 128.0 / 255.0).abs() < f32::EPSILON);
        assert!((color.g - 64.0 / 255.0).abs() < f32::EPSILON);
        assert!((color.b - 32.0 / 255.0).abs() < f32::EPSILON);
        assert!((color.a - 96.0 / 255.0).abs() < f32::EPSILON);
    }

    #[test]
    fn gpui_dash_mapping_uses_the_chart_dash_gap_pair() {
        let color = Color::rgba(10, 20, 30, 255);
        let stroke = Stroke::with_pattern(color, 2.5, StrokePattern::SparseDotted).unwrap();
        assert_eq!(stroke.dash_pattern(), Some([2.5, 10.0]));
        assert_eq!(gpui_dash_pattern(stroke), Some([px(2.5), px(10.0)]));
        let origin = point(px(0.0), px(0.0));
        let line_command = command(Primitive::Line {
            from: Point::new(0.0, 0.0).unwrap(),
            to: Point::new(1.0, 1.0).unwrap(),
            stroke,
        });
        let prepared = prepare_paths(&line_command, origin).expect("line produces one path");
        assert_eq!(prepared.into_paths().count(), 1);
    }

    #[test]
    fn scene_iteration_preserves_the_source_command_order() {
        let mut scene = RenderScene::new();
        let point = Point::new(0.0, 0.0).unwrap();
        scene
            .push(
                9,
                Primitive::Circle {
                    center: point,
                    radius: 2.0,
                    fill: Some(Color::rgba(1, 2, 3, 255)),
                    stroke: None,
                },
            )
            .unwrap();
        scene
            .push(
                -1,
                Primitive::Text {
                    origin: point,
                    content: "later".into(),
                    size: 12.0,
                    color: Color::rgba(4, 5, 6, 255),
                },
            )
            .unwrap();

        let layers = scene
            .commands()
            .iter()
            .map(SceneCommand::layer)
            .collect::<Vec<_>>();
        assert_eq!(layers, [9, -1]);
    }
}
