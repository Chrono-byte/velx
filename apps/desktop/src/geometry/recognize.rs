//! Port of Excalidraw convertToShape.ts and math/pca.ts at b7de45e8 (MIT).
use crate::model::{Point, Sample, Tool};
type P = [f64; 2];
fn distance(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn cross(o: P, a: P, b: P) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}
fn bounds(points: &[P]) -> (P, P) {
    points.iter().fold(
        ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
        |(mut min, mut max), p| {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
            (min, max)
        },
    )
}
#[allow(
    clippy::unwrap_used,
    reason = "Earlier guards establish that the drawing state and point collections are present."
)]
fn resample(points: &[P]) -> Vec<P> {
    let total: f64 = points.windows(2).map(|p| distance(p[0], p[1])).sum();
    if total == 0. {
        return vec![points[0]; 64];
    }
    let interval = total / 63.;
    let mut accumulated = 0.;
    let mut result = vec![points[0]];
    let mut prev = points[0];
    for &curr in &points[1..] {
        let segment = distance(curr, prev);
        if accumulated + segment >= interval {
            let mut remaining = interval - accumulated;
            while remaining <= segment + 1e-10 {
                let t = remaining / segment;
                let point = [
                    prev[0] + t * (curr[0] - prev[0]),
                    prev[1] + t * (curr[1] - prev[1]),
                ];
                result.push(point);
                if result.len() == 64 {
                    return result;
                }
                prev = point;
                remaining += interval;
            }
            accumulated = segment - (remaining - interval);
        } else {
            accumulated += segment;
        }
        prev = curr;
    }
    result.resize(64, *points.last().unwrap());
    result
}
#[allow(
    clippy::cast_precision_loss,
    reason = "Drawing coordinates and text layout use floating point pixel precision."
)]
fn moment(values: &[f64], order: i32) -> f64 {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    let sigma = variance.sqrt();
    if sigma > f64::EPSILON {
        values.iter().map(|v| (v - mean).powi(order)).sum::<f64>() / n / sigma.powi(order)
    } else {
        0.
    }
}
fn hull(points: &[P]) -> Vec<P> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    fn half(points: impl Iterator<Item = P>) -> Vec<P> {
        let mut chain = Vec::new();
        for p in points {
            while chain.len() >= 2 && cross(chain[chain.len() - 2], chain[chain.len() - 1], p) <= 0.
            {
                chain.pop();
            }
            chain.push(p);
        }
        chain.pop();
        chain
    }
    let mut result = half(sorted.iter().copied());
    result.extend(half(sorted.iter().rev().copied()));
    if result.len() < 3 {
        points.to_vec()
    } else {
        result
    }
}
fn area(points: &[P]) -> f64 {
    (0..points.len())
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.
}
fn segment_distance(p: P, a: P, b: P) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let length = dx * dx + dy * dy;
    if length == 0. {
        return distance(p, a);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0., 1.);
    distance(p, [a[0] + dx * t, a[1] + dy * t])
}
#[allow(
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    reason = "Drawing coordinates and text layout use floating point pixel precision. Earlier guards establish that the drawing state and point collections are present."
)]
fn classify(points: &[P], zoom: f32) -> Tool {
    let (min, max) = bounds(points);
    if points.len() < 3 || (max[0] - min[0]).max(max[1] - min[1]) * (zoom as f64) < 25. {
        return Tool::Pen;
    }
    let pts = resample(points);
    let length = pts.windows(2).map(|p| distance(p[0], p[1])).sum::<f64>();
    let gap = distance(pts[0], *pts.last().unwrap());
    if gap / length > 0.15 {
        let n = pts.len() as f64;
        let center = [
            pts.iter().map(|p| p[0]).sum::<f64>() / n,
            pts.iter().map(|p| p[1]).sum::<f64>() / n,
        ];
        let m20 = pts.iter().map(|p| (p[0] - center[0]).powi(2)).sum::<f64>() / n;
        let m02 = pts.iter().map(|p| (p[1] - center[1]).powi(2)).sum::<f64>() / n;
        let m11 = pts
            .iter()
            .map(|p| (p[0] - center[0]) * (p[1] - center[1]))
            .sum::<f64>()
            / n;
        let trace = m20 + m02;
        let diff = (m20 - m02).hypot(2. * m11);
        let major = (trace + diff) / 2.;
        let minor = (trace - diff) / 2.;
        let axis = if m11.abs() > f64::EPSILON {
            let x = major - m02;
            let norm = x.hypot(m11);
            [x / norm, m11 / norm]
        } else if m20 >= m02 {
            [1., 0.]
        } else {
            [0., 1.]
        };
        let projected: Vec<_> = pts
            .iter()
            .map(|p| (p[0] - center[0]) * axis[0] + (p[1] - center[1]) * axis[1])
            .collect();
        let start = pts[0];
        let tip = *pts
            .iter()
            .max_by(|a, b| distance(**a, start).total_cmp(&distance(**b, start)))
            .unwrap();
        let chord = distance(start, tip);
        let deviation = pts
            .iter()
            .filter(|p| distance(**p, tip) > chord * 0.5)
            .map(|p| segment_distance(*p, start, tip))
            .fold(0., f64::max);
        if (if major > 0. { minor / major } else { 1. }) > 0.25
            || (if chord > 0. { deviation / chord } else { 0. }) > 0.15
        {
            return Tool::Pen;
        }
        return if moment(&projected, 3).abs() >= 0.3 {
            Tool::Arrow
        } else {
            Tool::Line
        };
    }
    let turns: Vec<_> = (3..pts.len() - 3)
        .map(|i| {
            let a = pts[i - 3];
            let b = pts[i];
            let c = pts[i + 3];
            let v = [b[0] - a[0], b[1] - a[1]];
            let w = [c[0] - b[0], c[1] - b[1]];
            (v[0] * w[1] - v[1] * w[0])
                .atan2(v[0] * w[0] + v[1] * w[1])
                .abs()
        })
        .collect();
    let total = turns.iter().sum::<f64>();
    let mut taken = vec![false; turns.len()];
    let mut top4 = 0.;
    for _ in 0..4 {
        let mut peak = None;
        let mut max = 0.;
        for (i, turn) in turns.iter().enumerate() {
            if !taken[i] && *turn > max {
                peak = Some(i);
                max = *turn;
            }
        }
        let Some(peak) = peak else {
            break;
        };
        for i in peak.saturating_sub(3)..=(peak + 3).min(turns.len() - 1) {
            if !taken[i] {
                top4 += turns[i];
                taken[i] = true;
            }
        }
    }
    let corner = if total > 0. { top4 / total } else { 0. };
    let (min, max) = bounds(&pts);
    let box_area = (max[0] - min[0]) * (max[1] - min[1]);
    let fill = if box_area > 0. {
        area(&hull(&pts)) / box_area
    } else {
        0.
    };
    let kurtosis = moment(&pts.iter().map(|p| p[0]).collect::<Vec<_>>(), 4)
        * moment(&pts.iter().map(|p| p[1]).collect::<Vec<_>>(), 4);
    let mut best = Tool::Pen;
    let mut best_distance = 1.5;
    for (tool, h, c, k) in [
        (Tool::Rectangle, 1., 0.95, 1.83),
        (Tool::Diamond, 0.5, 0.95, 3.24),
        (Tool::Ellipse, std::f64::consts::PI / 4., 0.55, 2.25),
    ] {
        let distance = ((fill - h) / 0.2)
            .hypot((corner - c) / 0.2)
            .hypot((kurtosis - k) / 0.7);
        if distance < best_distance {
            best = tool;
            best_distance = distance;
        }
    }
    best
}
// Native extension: upstream has no triangle prototype, so a three-corner
// sketch can otherwise win the diamond prototype's half-bounding-box score.
#[allow(
    clippy::cast_precision_loss,
    reason = "Drawing coordinates and text layout use floating point pixel precision."
)]
fn triangle(points: &[P], zoom: f32) -> Option<[P; 3]> {
    let (min, max) = bounds(points);
    let diagonal = distance(min, max);
    if points.len() < 4 || (max[0] - min[0]).max(max[1] - min[1]) * (zoom as f64) < 25. {
        return None;
    }
    let length = points.windows(2).map(|p| distance(p[0], p[1])).sum::<f64>();
    let gap = distance(points[0], *points.last()?);
    if length <= 0. || gap > length * 0.15 || gap > diagonal * 0.2 {
        return None;
    }
    let stride = points.len().div_ceil(512);
    let sampled: Vec<_> = points
        .iter()
        .step_by(stride)
        .copied()
        .chain(points.last().copied())
        .collect();
    let mut corners = hull(&sampled);
    let hull_area = area(&corners);
    while corners.len() > 3 {
        let remove = (0..corners.len()).min_by(|a, b| {
            let cost = |i: usize| {
                cross(
                    corners[(i + corners.len() - 1) % corners.len()],
                    corners[i],
                    corners[(i + 1) % corners.len()],
                )
                .abs()
            };
            cost(*a).total_cmp(&cost(*b))
        })?;
        corners.remove(remove);
    }
    if corners.len() != 3 || hull_area <= 0. || area(&corners) / hull_area < 0.9 {
        return None;
    }
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[0]),
    ];
    let perimeter = edges.iter().map(|(a, b)| distance(*a, *b)).sum::<f64>();
    if length > perimeter * 1.3
        || edges
            .iter()
            .any(|(a, b)| distance(*a, *b) < diagonal * 0.15)
    {
        return None;
    }
    let errors: Vec<_> = sampled
        .iter()
        .map(|p| {
            edges
                .iter()
                .map(|(a, b)| segment_distance(*p, *a, *b))
                .fold(f64::INFINITY, f64::min)
        })
        .collect();
    if errors.iter().any(|d| *d > diagonal * 0.055)
        || (errors.iter().map(|d| d * d).sum::<f64>() / errors.len() as f64).sqrt()
            > diagonal * 0.025
    {
        return None;
    }
    Some([corners[0], corners[1], corners[2]])
}
#[allow(
    clippy::cast_precision_loss,
    reason = "Drawing coordinates and text layout use floating point pixel precision."
)]
fn fits_diamond(points: &[P]) -> bool {
    let (min, max) = bounds(points);
    let w = max[0] - min[0];
    let h = max[1] - min[1];
    if w <= 0. || h <= 0. {
        return false;
    }
    let tips = [[0.5, 0.], [1., 0.5], [0.5, 1.], [0., 0.5]];
    let points: Vec<_> = points
        .iter()
        .step_by(points.len().div_ceil(512))
        .map(|p| [(p[0] - min[0]) / w, (p[1] - min[1]) / h])
        .collect();
    if tips
        .iter()
        .any(|tip| points.iter().all(|p| distance(*p, *tip) > 0.18))
    {
        return false;
    }
    let error = points
        .iter()
        .map(|p| {
            (0..4)
                .map(|i| segment_distance(*p, tips[i], tips[(i + 1) % 4]))
                .fold(f64::INFINITY, f64::min)
                .powi(2)
        })
        .sum::<f64>()
        / points.len() as f64;
    error.sqrt() <= 0.075
}
#[allow(
    clippy::cast_possible_truncation,
    clippy::unwrap_used,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API. Earlier guards establish that the drawing state and point collections are present."
)]
pub fn recognize(samples: &[Sample], zoom: f32) -> (Tool, Vec<Sample>) {
    if samples.is_empty() {
        return (Tool::Pen, Vec::new());
    }
    let points: Vec<_> = samples
        .iter()
        .map(|s| [s.point.x as f64, s.point.y as f64])
        .collect();
    if let Some(corners) = triangle(&points, zoom) {
        let result = corners
            .into_iter()
            .chain(std::iter::once(corners[0]))
            .map(|p| Sample::new(Point::new(p[0] as f32, p[1] as f32), None))
            .collect();
        return (Tool::Line, result);
    }
    let mut tool = classify(&points, zoom);
    if tool == Tool::Diamond && !fits_diamond(&points) {
        tool = Tool::Pen;
    }
    let (min, max) = bounds(&points);
    let to_sample = |p: P| Sample::new(Point::new(p[0] as f32, p[1] as f32), None);
    let result = match tool {
        Tool::Rectangle | Tool::Diamond | Tool::Ellipse => vec![to_sample(min), to_sample(max)],
        Tool::Line => vec![samples[0].clone(), samples.last().unwrap().clone()],
        Tool::Arrow => {
            let start = points[0];
            let cx = (min[0] + max[0]) / 2.;
            let cy = (min[1] + max[1]) / 2.;
            let perimeter = [
                min,
                [cx, min[1]],
                [max[0], min[1]],
                [max[0], cy],
                max,
                [cx, max[1]],
                [min[0], max[1]],
                [min[0], cy],
            ];
            let mut ideal = min;
            let mut longest = -1.;
            for p in perimeter {
                let d = distance(p, start);
                if d > longest {
                    longest = d;
                    ideal = p;
                }
            }
            let mut end = *points.last().unwrap();
            let mut closest = f64::INFINITY;
            for &p in &points {
                let d = distance(p, ideal);
                if d < closest {
                    closest = d;
                    end = p;
                }
            }
            if distance(start, end) < 60. {
                tool = Tool::Line;
            }
            vec![to_sample(start), to_sample(end)]
        }
        _ => samples.to_vec(),
    };
    (tool, result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noisy_rotated_triangles_keep_their_vertices_and_diamonds_still_work() {
        for corners in [
            [[0., 100.], [50., 0.], [100., 100.]],
            [[0., 0.], [140., 0.], [0., 100.]],
            [[0., 90.], [25., 0.], [140., 120.]],
        ] {
            for angle in [0., 0.4, 1.1, 2.2] {
                let mut points = Vec::new();
                for i in 0..3 {
                    let a = corners[i];
                    let b = corners[(i + 1) % 3];
                    for j in 0..25 {
                        let t = j as f32 / 25.;
                        let wobble = (t * std::f32::consts::PI).sin();
                        let p = Point::new(
                            a[0] + (b[0] - a[0]) * t + 1.2 * (j as f32).sin() * wobble,
                            a[1] + (b[1] - a[1]) * t + 1.2 * (j as f32 * 1.7).cos() * wobble,
                        )
                        .rotate(Point::new(60., 50.), angle);
                        points.push(Sample::new(p, None));
                    }
                }
                points.push(points[0].clone());
                let (tool, result) = recognize(&points, 1.);
                assert_eq!(tool, Tool::Line, "{corners:?} angle {angle}");
                assert_eq!(result.len(), 4);
                assert_eq!(result.first(), result.last());
                for corner in corners {
                    let expected =
                        Point::new(corner[0], corner[1]).rotate(Point::new(60., 50.), angle);
                    assert!(result.iter().any(|p| p.point.distance(expected) < 5.));
                }
            }
        }
        let diamond = [[50., 0.], [100., 50.], [50., 100.], [0., 50.], [50., 0.]]
            .map(|p| Sample::new(Point::new(p[0], p[1]), None));
        assert_eq!(recognize(&diamond, 1.).0, Tool::Diamond);
        let kite = [[50., 0.], [100., 80.], [50., 100.], [0., 80.], [50., 0.]]
            .map(|p| Sample::new(Point::new(p[0], p[1]), None));
        assert_ne!(recognize(&kite, 1.).0, Tool::Diamond);
        let open = [[0., 100.], [50., 0.], [100., 100.]]
            .map(|p| Sample::new(Point::new(p[0], p[1]), None));
        let (_, result) = recognize(&open, 1.);
        assert_ne!(result.first(), result.last());
    }
    #[test]
    fn triangular_sketch_keeps_three_corners_instead_of_becoming_a_diamond() {
        let points = [[0., 100.], [50., 0.], [100., 100.], [0., 100.]]
            .map(|p| Sample::new(Point::new(p[0], p[1]), None));
        let (tool, points) = recognize(&points, 1.);
        assert_eq!(
            tool,
            Tool::Line,
            "triangle must be a closed three-sided polygon, not a diamond"
        );
        assert_eq!(points.len(), 4);
        assert_eq!(points.first(), points.last());
    }
}
