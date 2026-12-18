//! Time/price anchored geometric drawing primitives and projection helpers.
#[cfg(test)]
use candela_chart::data::LogicalIndex;
use candela_chart::{
    render::{Point, Rect},
    scale::{HorizontalScaleTransform, LogicalCoordinate, PriceScale, PriceTransform},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GeometricDrawingKind {
    TrendLine,
    Ray,
    Rectangle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawingAnchor {
    logical: f64,
    price: f64,
}

impl DrawingAnchor {
    pub fn new(logical: f64, price: f64) -> Option<Self> {
        (logical.is_finite() && price.is_finite()).then_some(Self { logical, price })
    }

    #[cfg(test)]
    pub fn from_index(index: LogicalIndex, price: f64) -> Option<Self> {
        Self::new(index.get() as f64, price)
    }

    pub const fn logical(self) -> f64 {
        self.logical
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectedDrawing {
    pub first: Point,
    pub second: Point,
    pub rectangle: Option<Rect>,
}

impl GeometricDrawingKind {
    pub fn project(
        self,
        first: DrawingAnchor,
        second: DrawingAnchor,
        plot: (f64, f64, f64, f64),
        horizontal: HorizontalScaleTransform,
        price: &PriceScale,
    ) -> Option<ProjectedDrawing> {
        let (plot_x, plot_y, plot_width, plot_height) = plot;
        if ![plot_x, plot_y, plot_width, plot_height]
            .iter()
            .all(|v| v.is_finite())
            || plot_width <= 0.0
            || plot_height <= 0.0
        {
            return None;
        }
        let project_anchor = |anchor: DrawingAnchor| -> Option<Point> {
            let x = horizontal
                .logical_to_screen(LogicalCoordinate::new(anchor.logical()).ok()?)
                .ok()?
                .get()
                + plot_x;
            let y = price
                .price_to_coordinate(anchor.price, &PriceTransform::normal())
                .ok()?
                .get()
                + plot_y;
            Point::new(x, y).ok()
        };
        let first_point = project_anchor(first)?;
        let second_point = project_anchor(second)?;
        let rectangle = if self == Self::Rectangle {
            let x = first_point.x().min(second_point.x());
            let y = first_point.y().min(second_point.y());
            Some(
                Rect::new(
                    Point::new(x, y).ok()?,
                    (first_point.x() - second_point.x()).abs(),
                    (first_point.y() - second_point.y()).abs(),
                )
                .ok()?,
            )
        } else {
            None
        };
        let (first_point, second_point) = if self == Self::Ray {
            let dx = second_point.x() - first_point.x();
            let dy = second_point.y() - first_point.y();
            if dx.abs() <= f64::EPSILON {
                return None;
            }
            let scale = if dx > 0.0 {
                (plot_x + plot_width - first_point.x()) / dx
            } else {
                (plot_x - first_point.x()) / dx
            };
            let end =
                Point::new(first_point.x() + dx * scale, first_point.y() + dy * scale).ok()?;
            (first_point, end)
        } else {
            (first_point, second_point)
        };
        Some(ProjectedDrawing {
            first: first_point,
            second: second_point,
            rectangle,
        })
    }
}

#[cfg(test)]
pub fn distance_to_segment(point: Point, start: Point, end: Point) -> f64 {
    let dx = end.x() - start.x();
    let dy = end.y() - start.y();
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f64::EPSILON {
        return ((point.x() - start.x()).powi(2) + (point.y() - start.y()).powi(2)).sqrt();
    }
    let t = (((point.x() - start.x()) * dx + (point.y() - start.y()) * dy) / length_squared)
        .clamp(0.0, 1.0);
    let x = start.x() + t * dx;
    let y = start.y() + t * dy;
    ((point.x() - x).powi(2) + (point.y() - y).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use candela_chart::scale::{PriceScaleMode, PriceScaleOptions, PriceScaleRange};

    fn scales() -> (HorizontalScaleTransform, PriceScale) {
        let horizontal =
            HorizontalScaleTransform::new(400.0, 8.0, 0.0, LogicalIndex::new(50)).unwrap();
        let price = PriceScale::new(
            200.0,
            PriceScaleRange::new(0.0, 100.0).unwrap(),
            PriceScaleOptions::new(PriceScaleMode::Normal),
        )
        .unwrap();
        (horizontal, price)
    }

    #[test]
    fn anchors_reject_non_finite_coordinates() {
        assert!(DrawingAnchor::new(f64::NAN, 10.0).is_none());
        assert!(DrawingAnchor::new(1.0, f64::INFINITY).is_none());
        assert_eq!(
            DrawingAnchor::from_index(LogicalIndex::new(3), 12.5)
                .unwrap()
                .logical(),
            3.0
        );
    }

    #[test]
    fn trend_and_rectangle_project_from_time_price_anchors() {
        let (horizontal, price) = scales();
        let a = DrawingAnchor::new(10.0, 20.0).unwrap();
        let b = DrawingAnchor::new(30.0, 80.0).unwrap();
        let trend = GeometricDrawingKind::TrendLine
            .project(a, b, (20.0, 10.0, 400.0, 200.0), horizontal, &price)
            .unwrap();
        assert!(trend.second.x() > trend.first.x());
        assert!(trend.second.y() < trend.first.y());
        let rectangle = GeometricDrawingKind::Rectangle
            .project(a, b, (20.0, 10.0, 400.0, 200.0), horizontal, &price)
            .unwrap();
        assert!(rectangle.rectangle.unwrap().width() > 0.0);
    }

    #[test]
    fn ray_extends_to_the_plot_edge_and_segment_distance_is_stable() {
        let (horizontal, price) = scales();
        let a = DrawingAnchor::new(10.0, 20.0).unwrap();
        let b = DrawingAnchor::new(30.0, 80.0).unwrap();
        let ray = GeometricDrawingKind::Ray
            .project(a, b, (20.0, 10.0, 400.0, 200.0), horizontal, &price)
            .unwrap();
        assert!((ray.second.x() - 420.0).abs() < 1e-6);
        let midpoint = Point::new(
            (ray.first.x() + ray.second.x()) / 2.0,
            (ray.first.y() + ray.second.y()) / 2.0,
        )
        .unwrap();
        assert!(distance_to_segment(midpoint, ray.first, ray.second) < 1e-6);
    }
}
