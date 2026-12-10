//! Excalidraw getCurveShape + points-on-curve subdivision (tolerance 10).
use crate::model::{Content, Element, Point, Tool};
use rough_rs::{OpSetType, OpType};
type P = [f64; 2];
fn midpoint(a: P, b: P) -> P {
    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]
}
fn sample(c: [P; 4], out: &mut Vec<P>, depth: u8) {
    let [a, b, c, d] = c;
    let ux = (3. * b[0] - 2. * a[0] - d[0]).powi(2);
    let uy = (3. * b[1] - 2. * a[1] - d[1]).powi(2);
    let vx = (3. * c[0] - 2. * d[0] - a[0]).powi(2);
    let vy = (3. * c[1] - 2. * d[1] - a[1]).powi(2);
    if depth == 32 || ux.max(vx) + uy.max(vy) < 10. {
        if out
            .last()
            .is_none_or(|p| (p[0] - a[0]).hypot(p[1] - a[1]) > 1.)
        {
            out.push(a);
        }
        out.push(d);
    } else {
        let ab = midpoint(a, b);
        let bc = midpoint(b, c);
        let cd = midpoint(c, d);
        let abc = midpoint(ab, bc);
        let bcd = midpoint(bc, cd);
        let mid = midpoint(abc, bcd);
        sample([a, ab, abc, mid], out, depth + 1);
        sample([mid, bcd, cd, d], out, depth + 1);
    }
}
// points-on-curve Ramer–Douglas–Peucker simplification, with an explicit
// stack to keep long imported paths from exhausting the native call stack.
fn simplify(points: &[P], epsilon: f64) -> Vec<P> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut out = Vec::new();
    let mut stack = vec![(0, points.len())];
    while let Some((start, end)) = stack.pop() {
        let a = points[start];
        let b = points[end - 1];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = dx * dx + dy * dy;
        let mut max = 0.;
        let mut index = start + 1;
        for (i, p) in points.iter().enumerate().take(end - 1).skip(start + 1) {
            let t = if len == 0. {
                0.
            } else {
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0., 1.)
            };
            let distance = (p[0] - (a[0] + dx * t)).powi(2) + (p[1] - (a[1] + dy * t)).powi(2);
            if distance > max {
                max = distance;
                index = i;
            }
        }
        if max.sqrt() > epsilon {
            stack.push((index, end));
            stack.push((start, index + 1));
        } else {
            if out.is_empty() {
                out.push(a);
            }
            out.push(b);
        }
    }
    out
}
/// Selection tests use the undashed body curves, including both rough passes.
/// Arrowheads are intentionally absent, as in upstream getElementLineSegments.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
pub(super) fn linear_outlines(element: &Element) -> Option<Vec<Vec<Point>>> {
    let Content::Stroke {
        tool: tool @ (Tool::Line | Tool::Arrow),
        points,
        ..
    } = &element.content
    else {
        return None;
    };
    let (origin, drawable) = super::rough_drawable(element)?;
    let ops = &drawable
        .sets
        .iter()
        .find(|s| s.set_type == OpSetType::Path)?
        .ops;
    let center = element.center();
    let angle = element.appearance.angle as f64;
    let (sin, cos) = angle.sin_cos();
    let transform = |x: f64, y: f64| {
        let x = x + origin.x as f64 - center.x as f64;
        let y = y + origin.y as f64 - center.y as f64;
        [
            center.x as f64 + x * cos - y * sin,
            center.y as f64 + x * sin + y * cos,
        ]
    };
    let closed =
        *tool == Tool::Line && element.appearance.fill.is_some() && super::path_is_loop(points);
    if closed {
        let mut polygon = Vec::new();
        if !element.appearance.rounded {
            polygon = points
                .iter()
                .map(|p| transform((p.point.x - origin.x) as f64, (p.point.y - origin.y) as f64))
                .collect();
        } else {
            let mut control = Vec::new();
            let mut odd = false;
            for op in ops {
                match op.op {
                    OpType::Move => {
                        odd = !odd;
                        if odd {
                            control.push([op.data[0], op.data[1]]);
                        }
                    }
                    OpType::BCurveTo if odd => {
                        for pair in op.data.as_chunks::<2>().0 {
                            control.push([pair[0], pair[1]]);
                        }
                    }
                    OpType::LineTo if odd => control.push([op.data[0], op.data[1]]),
                    _ => {}
                }
            }
            let mut sampled = Vec::new();
            for i in (0..control.len().saturating_sub(3)).step_by(3) {
                sample(
                    [control[i], control[i + 1], control[i + 2], control[i + 3]],
                    &mut sampled,
                    0,
                );
            }
            polygon.extend(
                simplify(&sampled, 5.)
                    .into_iter()
                    .map(|p| transform(p[0], p[1])),
            );
        }
        if let (Some(first), Some(last)) = (polygon.first(), polygon.last())
            && (first[0] - last[0]).hypot(first[1] - last[1]) > 0.0001
        {
            polygon.push(*first);
        }
        return Some(vec![
            polygon
                .into_iter()
                .map(|p| Point::new(p[0] as f32, p[1] as f32))
                .collect(),
        ]);
    }
    let mut result = Vec::new();
    let mut start = [0., 0.];
    for op in ops {
        let d = &op.data;
        match op.op {
            OpType::Move => start = transform(d[0], d[1]),
            OpType::BCurveTo => {
                let end = transform(d[4], d[5]);
                let mut points = Vec::new();
                sample(
                    [start, transform(d[0], d[1]), transform(d[2], d[3]), end],
                    &mut points,
                    0,
                );
                result.push(
                    points
                        .into_iter()
                        .map(|p| Point::new(p[0] as f32, p[1] as f32))
                        .collect(),
                );
                start = end;
            }
            // getCurveShape handles cubic operations only.
            OpType::LineTo => {}
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Appearance, Fade, Sample, StrokeStyle};
    #[test]
    fn open_lines_with_saved_fill_do_not_paint_or_hit_an_interior() {
        use std::sync::Arc;
        let make = |end: Point| Element {
            content: Content::Stroke {
                tool: Tool::Line,
                points: [
                    Point::new(0., 0.),
                    Point::new(120., 0.),
                    Point::new(60., 80.),
                    end,
                ]
                .into_iter()
                .map(|p| Sample::new(p, None))
                .collect(),
                ink: None,
            },
            color: [0, 0, 0],
            width: 2.,
            fade: Fade::Off,
            created: 0.,
            appearance: Appearance {
                fill: Some([255, 0, 0]),
                ..Default::default()
            },
        };
        let open = Arc::new(make(Point::new(9., 0.)));
        let closed = Arc::new(make(Point::new(8., 0.)));
        assert!(
            super::super::rough_drawable(&open)
                .unwrap()
                .1
                .sets
                .iter()
                .all(|s| s.set_type == OpSetType::Path)
        );
        assert!(
            super::super::rough_drawable(&closed)
                .unwrap()
                .1
                .sets
                .iter()
                .any(|s| s.set_type == OpSetType::FillPath)
        );
        for (element, expected) in [(open, false), (closed, true)] {
            let board = crate::engine::Board {
                elements: vec![element],
            };
            let mut engine = crate::engine::Engine::default();
            engine.boards.insert("test".into(), board);
            assert_eq!(
                engine.pick("test", Point::new(60., 30.), 0.).is_some(),
                expected
            );
        }
    }
    #[test]
    fn sampled_body_curves_match_upstream_including_rotation_and_dashes() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Case {
            name: String,
            tool: Tool,
            fill: bool,
            points: Vec<[f32; 2]>,
            width: f32,
            roughness: f32,
            seed: u64,
            rounded: bool,
            stroke_style: StrokeStyle,
            angle: f32,
            outlines: Vec<Vec<[f64; 2]>>,
        }
        #[derive(serde::Deserialize)]
        struct Reference {
            revision: String,
            cases: Vec<Case>,
        }
        let reference: Reference = serde_json::from_str(include_str!(
            "../tests/fixtures/excalidraw-selection-curves.json"
        ))
        .unwrap();
        assert_eq!(
            reference.revision,
            "b7de45e88111f5680ae4bb3c3f3541c7d3b279fe"
        );
        assert_eq!(reference.cases.len(), 168);
        for case in reference.cases {
            let element = Element {
                content: Content::Stroke {
                    tool: case.tool,
                    points: case
                        .points
                        .iter()
                        .map(|p| Sample::new(Point::new(p[0], p[1]), None))
                        .collect(),
                    ink: None,
                },
                color: [0, 0, 0],
                width: case.width,
                fade: Fade::Off,
                created: 0.,
                appearance: Appearance {
                    seed: case.seed,
                    fill: case.fill.then_some([255, 0, 0]),
                    roughness: case.roughness,
                    rounded: case.rounded,
                    stroke_style: case.stroke_style,
                    angle: case.angle,
                    ..Default::default()
                },
            };
            let actual = linear_outlines(&element).unwrap();
            assert_eq!(
                actual.len(),
                case.outlines.len(),
                "{} curve count",
                case.name
            );
            for (actual, expected) in actual.iter().zip(&case.outlines) {
                assert_eq!(actual.len(), expected.len(), "{} sample count", case.name);
                for (actual, expected) in actual.iter().zip(expected) {
                    assert!(
                        (actual.x as f64 - expected[0]).abs() < 0.00002
                            && (actual.y as f64 - expected[1]).abs() < 0.00002,
                        "{} {:?} != {:?}",
                        case.name,
                        actual,
                        expected
                    );
                }
            }
        }
    }
}
