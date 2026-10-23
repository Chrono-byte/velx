use crate::model::{InkOptions, Point, Sample, Tool};

mod arrowheads;
mod bucket;
mod dash;
mod frame;
mod lasso;
pub use frame::{frame_contains, resized_frame_member};
mod selection_curve;
pub use lasso::lasso_contains;
mod pressure;
mod recognize;
mod rough;
mod rounded;
pub use dash::stroke_ops;
#[cfg(test)]
pub use rough::rough_sets;
pub use rough::{arrowhead_shapes, rough_drawable, rough_paths};
pub use rounded::outline as rounded_outline;
mod text;
pub use bucket::bucket_polygon;
pub use recognize::recognize;
pub use text::wrap_text;
mod uniform;
pub use uniform::laser_outline;

pub(crate) const EXCALIDRAW_PRESSURE_WIDTH_RATIO: f64 = 4.25 / 2.8;

/// Match Excalidraw's pen modes. Width remains a nominal diameter in Velx;
/// Excalidraw's constant-width stroke has diameter 2.8 * its strokeWidth.
#[allow(
    clippy::cast_possible_truncation,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
)]
pub fn stroke_geometry(
    samples: &[Sample],
    width: f32,
    highlighter: bool,
    ink: Option<InkOptions>,
) -> PenGeometry {
    let Some(ink) = ink.filter(|_| !highlighter) else {
        return ink_geometry(samples, width, highlighter);
    };
    let outline = if !width.is_finite()
        || width <= 0.0
        || samples
            .iter()
            .any(|s| !s.point.finite() || !s.pressure.is_finite())
    {
        Vec::new()
    } else if !ink.pressure {
        uniform::outline(samples, width as f64 / 2.0, ink.precise)
    } else {
        use perfect_freehand::{InputPoint, StrokeOptions, get_stroke_points};
        let input: Vec<_> = samples
            .iter()
            .map(|s| {
                InputPoint::Array(
                    [s.point.x as f64, s.point.y as f64],
                    (!ink.simulate_pressure).then_some(s.pressure as f64),
                )
            })
            .collect();
        let options = StrokeOptions {
            size: Some(width as f64 * EXCALIDRAW_PRESSURE_WIDTH_RATIO),
            thinning: Some(0.6),
            smoothing: Some(0.5),
            streamline: Some(if ink.precise { 0.2 } else { 0.5 }),
            easing: Some(|t| (t * std::f64::consts::FRAC_PI_2).sin()),
            simulate_pressure: Some(ink.simulate_pressure),
            last: Some(true),
            ..Default::default()
        };
        let mut points = get_stroke_points(&input, &options);
        // The JS array API starts missing pressure at 0.25; the Rust port
        // defaults it to 0.5. This affects simulated pressure for the whole line.
        if ink.simulate_pressure
            && let Some(first) = points.first_mut()
        {
            first.pressure = 0.25;
        }
        pressure::outline(&points, &options)
            .into_iter()
            .map(|[x, y]| Point::new(x as f32, y as f32))
            .collect()
    };
    PenGeometry {
        outline,
        boundary: Default::default(),
    }
}

/// A closed quadratic outline shared by painting and eraser hit testing.
pub struct PenGeometry {
    pub outline: Vec<Point>,
    boundary: std::sync::OnceLock<Vec<Point>>,
}

/// Exercised by geometry unit tests only; production uses `ink_geometry`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn pen_geometry(samples: &[Sample], width: f32) -> PenGeometry {
    ink_geometry(samples, width, false)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
)]
pub fn ink_geometry(samples: &[Sample], width: f32, highlighter: bool) -> PenGeometry {
    use perfect_freehand::{InputPoint, StrokeOptions, TaperOptions, get_stroke};

    if !width.is_finite()
        || width <= 0.0
        || samples
            .iter()
            .any(|s| !s.point.finite() || !s.pressure.is_finite())
    {
        return PenGeometry {
            outline: Vec::new(),
            boundary: Default::default(),
        };
    }
    let mut input: Vec<_> = samples
        .iter()
        .map(|sample| {
            InputPoint::Array(
                [sample.point.x as f64, sample.point.y as f64],
                Some(sample.pressure as f64),
            )
        })
        .collect();
    // The port replaces pressures on two-point strokes with 0.5. Supply the
    // interpolated samples ourselves so short stylus strokes keep their force.
    if let [a, b] = samples {
        input = (0_u8..=4)
            .map(|i| {
                let t = f32::from(i) / 4.0;
                InputPoint::Array(
                    [
                        (a.point.x + (b.point.x - a.point.x) * t) as f64,
                        (a.point.y + (b.point.y - a.point.y) * t) as f64,
                    ],
                    Some((a.pressure + (b.pressure - a.pressure) * t) as f64),
                )
            })
            .collect();
    }
    let cap = TaperOptions {
        cap: Some(!highlighter),
        ..Default::default()
    };
    let outline = get_stroke(
        &input,
        &StrokeOptions {
            size: Some(width as f64),
            thinning: Some(if highlighter { 0.0 } else { 1.0 }),
            smoothing: Some(0.5),
            streamline: Some(0.35),
            simulate_pressure: Some(false),
            start: Some(cap.clone()),
            end: Some(cap),
            last: Some(true),
            ..Default::default()
        },
    )
    .into_iter()
    .map(|[x, y]| Point::new(x as f32, y as f32))
    .collect();
    PenGeometry {
        outline,
        boundary: Default::default(),
    }
}

impl PenGeometry {
    /// Midpoint quadratic interpolation, also used by Perfect Freehand's SVG
    /// rendering recipe. Cycling the points avoids a straight closing seam.
    pub fn curves(&self) -> impl Iterator<Item = (Point, Point, Point)> {
        let n = self.outline.len();
        (0..n).map(move |i| {
            let control = self.outline[i];
            (
                midpoint(self.outline[(i + n - 1) % n], control),
                control,
                midpoint(control, self.outline[(i + 1) % n]),
            )
        })
    }

    pub fn intersects_sweep(&self, from: Point, to: Point, radius: f32) -> bool {
        let boundary = self.boundary.get_or_init(|| {
            let mut boundary = Vec::new();
            for (from, control, to) in self.curves() {
                flatten_curve(from, control, to, &mut boundary, 0);
            }
            boundary
        });
        let n = boundary.len();
        let mut winding = 0_i32;
        for i in 0..n {
            let a = boundary[i];
            let b = boundary[(i + 1) % n];
            if segment_distance(from, to, a, b) <= radius {
                return true;
            }
            if a.y <= from.y && b.y > from.y && cross(a, b, from) > 0.0 {
                winding += 1;
            } else if a.y > from.y && b.y <= from.y && cross(a, b, from) < 0.0 {
                winding -= 1;
            }
        }
        winding != 0
    }
}

fn midpoint(a: Point, b: Point) -> Point {
    Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

fn flatten_curve(from: Point, control: Point, to: Point, out: &mut Vec<Point>, depth: u8) {
    const MAX_DEPTH: u8 = 16;
    const TOLERANCE_LOGICAL_PX: f32 = 0.025;
    if depth == MAX_DEPTH || point_segment_distance(control, from, to) <= TOLERANCE_LOGICAL_PX {
        out.push(from);
    } else {
        let a = midpoint(from, control);
        let b = midpoint(control, to);
        let mid = midpoint(a, b);
        flatten_curve(from, a, mid, out, depth + 1);
        flatten_curve(mid, b, to, out, depth + 1);
    }
}

fn cross(a: Point, b: Point, c: Point) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

pub fn arrow_head(start: Point, end: Point, _width: f32) -> [Point; 2] {
    let distance = start.distance(end);
    if distance <= f32::EPSILON {
        return [end; 2];
    }
    let length = 25_f32.min(distance * 0.5);
    let shrinkage = ((25. - length) / 15.).clamp(0., 1.);
    let angle = (20. + 10. * shrinkage).to_radians();
    let backward = Point::new(
        end.x + (start.x - end.x) / distance * length,
        end.y + (start.y - end.y) / distance * length,
    );
    [backward.rotate(end, -angle), backward.rotate(end, angle)]
}

pub fn paths(tool: Tool, samples: &[Sample], width: f32) -> Vec<Vec<Point>> {
    let Some(first) = samples.first() else {
        return Vec::new();
    };
    let start = first.point;
    let end = samples.last().map_or(start, |s| s.point);
    match tool {
        Tool::Arrow => {
            let tangent = samples
                .get(samples.len().saturating_sub(2))
                .map_or(start, |s| s.point);
            let [a, b] = arrow_head(tangent, end, width);
            vec![samples.iter().map(|s| s.point).collect(), vec![a, end, b]]
        }
        Tool::Rectangle | Tool::Frame => vec![vec![
            start,
            Point::new(end.x, start.y),
            end,
            Point::new(start.x, end.y),
            start,
        ]],
        Tool::Diamond => {
            // getDiamondPoints in Excalidraw adds one pixel after flooring.
            let left = start.x.min(end.x);
            let top = start.y.min(end.y);
            let right = start.x.max(end.x);
            let bottom = start.y.max(end.y);
            let cx = left + ((right - left) / 2.).floor() + 1.;
            let cy = top + ((bottom - top) / 2.).floor() + 1.;
            vec![vec![
                Point::new(cx, top),
                Point::new(right, cy),
                Point::new(cx, bottom),
                Point::new(left, cy),
                Point::new(cx, top),
            ]]
        }
        Tool::Ellipse => {
            let center = Point::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
            let rx = (end.x - start.x).abs() / 2.0;
            let ry = (end.y - start.y).abs() / 2.0;
            vec![
                (0_u8..=128)
                    .map(|i| {
                        let angle = f32::from(i) * std::f32::consts::TAU / 128.0;
                        Point::new(center.x + rx * angle.cos(), center.y + ry * angle.sin())
                    })
                    .collect(),
            ]
        }
        Tool::Line => vec![samples.iter().map(|s| s.point).collect()],
        _ => vec![samples.iter().map(|s| s.point).collect()],
    }
}

pub fn polygon_contains(polygon: &[Point], point: Point) -> bool {
    let mut inside = false;
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[(i + 1) % polygon.len()];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

pub fn point_segment_distance(point: Point, a: Point, b: Point) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length = dx * dx + dy * dy;
    if length <= f32::EPSILON {
        return point.distance(a);
    }
    let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / length).clamp(0.0, 1.0);
    point.distance(Point::new(a.x + t * dx, a.y + t * dy))
}

pub fn segment_distance(a: Point, b: Point, c: Point, d: Point) -> f32 {
    if cross(a, b, c) * cross(a, b, d) < 0.0 && cross(c, d, a) * cross(c, d, b) < 0.0 {
        return 0.0;
    }
    point_segment_distance(a, c, d)
        .min(point_segment_distance(b, c, d))
        .min(point_segment_distance(c, a, b))
        .min(point_segment_distance(d, a, b))
}

/// Convert a local logical selection to a bounded physical screenshot region.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional. Logical pixel coordinates and text layout use f32; subpixel rounding is intentional. Pixel extents are nonnegative; float-to-integer casts saturate at the native bounds."
)]
pub fn capture_region(a: Point, b: Point, scale: f32, width: u32, height: u32) -> Option<[u32; 4]> {
    if !a.finite() || !b.finite() || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let left = (a.x.min(b.x) * scale).floor().clamp(0.0, width as f32) as u32;
    let top = (a.y.min(b.y) * scale).floor().clamp(0.0, height as f32) as u32;
    let right = (a.x.max(b.x) * scale).ceil().clamp(0.0, width as f32) as u32;
    let bottom = (a.y.max(b.y) * scale).ceil().clamp(0.0, height as f32) as u32;
    if right > left && bottom > top {
        Some([left, top, right - left, bottom - top])
    } else {
        None
    }
}

/// Excalidraw isPathALoop uses eight scene pixels at the default zoom.
pub fn path_is_loop(points: &[Sample]) -> bool {
    points.len() >= 3 && points[0].point.distance(points[points.len() - 1].point) <= 8.
}

#[cfg(test)]
mod ink_tests {
    use super::*;

    #[test]
    fn small_pointer_jitter_is_smoothed_before_building_the_outline() {
        let samples: Vec<_> = (0..100)
            .map(|i| {
                Sample::new(
                    Point::new(i as f32 * 4.0, if i % 2 == 0 { 1.0 } else { -1.0 }),
                    None,
                )
            })
            .collect();
        let ink = pen_geometry(&samples, 2.0);
        let middle: Vec<_> = ink
            .outline
            .iter()
            .filter(|p| p.x > 50.0 && p.x < 350.0)
            .collect();
        assert!(!middle.is_empty());
        assert!(middle.iter().all(|p| p.y.abs() < 1.8));
        let curves: Vec<_> = ink.curves().collect();
        for i in 0..curves.len() {
            assert_eq!(curves[i].2, curves[(i + 1) % curves.len()].0);
        }
    }

    #[test]
    fn two_point_strokes_preserve_pressure_and_highlighter_width_is_constant() {
        let samples = |pressure| {
            [
                Sample::new(Point::new(0.0, 0.0), Some(pressure)),
                Sample::new(Point::new(100.0, 0.0), Some(pressure)),
            ]
        };
        let thick = pen_geometry(&samples(1.0), 20.0);
        let thin = pen_geometry(&samples(0.1), 20.0);
        let edge = Point::new(50.0, 18.0);
        assert!(thick.intersects_sweep(edge, edge, 0.0));
        assert!(!thin.intersects_sweep(edge, edge, 0.0));
        assert_eq!(
            ink_geometry(&samples(0.1), 20.0, true).outline,
            ink_geometry(&samples(1.0), 20.0, true).outline,
        );
    }

    #[test]
    fn empty_and_repeated_samples_produce_safe_geometry() {
        assert!(pen_geometry(&[], 10.0).outline.is_empty());
        let at = Point::new(10.0, 10.0);
        let ink = pen_geometry(&vec![Sample::new(at, None); 3], 10.0);
        assert!(ink.outline.iter().all(|p| p.finite()));
        assert!(ink.intersects_sweep(at, at, 0.0));
        assert!(!ink.intersects_sweep(Point::new(100.0, 100.0), Point::new(100.0, 100.0), 1.0));
    }
}
