//! Rounded paths from Excalidraw shape.ts at the pinned upstream revision.
use crate::model::Tool;

pub(super) fn path(tool: Tool, w: f64, h: f64) -> Option<String> {
    match tool {
        Tool::Rectangle => {
            let r = (w.min(h) * 0.25).min(32.);
            Some(format!(
                "M {r} 0 L {} 0 Q {w} 0, {w} {r} L {w} {} Q {w} {h}, {} {h} L {r} {h} Q 0 {h}, 0 {} L 0 {r} Q 0 0, {r} 0",
                w - r,
                h - r,
                w - r,
                h - r
            ))
        }
        Tool::Diamond => {
            let tx = (w / 2.).floor() + 1.;
            let ry = (h / 2.).floor() + 1.;
            let vr = tx * 0.25;
            let hr = ry * 0.25;
            Some(format!(
                "M {} {hr} L {} {} C {w} {ry}, {w} {ry}, {} {} L {} {} C {tx} {h}, {tx} {h}, {} {} L {vr} {} C 0 {ry}, 0 {ry}, {vr} {} L {} {hr} C {tx} 0, {tx} 0, {} {hr}",
                tx + vr,
                w - vr,
                ry - hr,
                w - vr,
                ry + hr,
                tx + vr,
                h - hr,
                tx - vr,
                h - hr,
                ry + hr,
                ry - hr,
                tx - vr,
                tx + vr
            ))
        }
        _ => None,
    }
}

/// Ideal rounded boundary, without rough strokes, dash gaps or fill hatching.
/// Shared by enclosure, binding and filled-interior hit testing.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
pub fn outline(element: &crate::model::Element) -> Option<Vec<crate::model::Point>> {
    use crate::model::{Content, Point};
    use rough_rs::{Config, Generator, OpSetType, OpType, Options};
    if !element.appearance.rounded || element.appearance.fill_only {
        return None;
    }
    let Content::Stroke { tool, points, .. } = &element.content else {
        return None;
    };
    let min = Point::new(
        points
            .iter()
            .map(|p| p.point.x)
            .fold(f32::INFINITY, f32::min),
        points
            .iter()
            .map(|p| p.point.y)
            .fold(f32::INFINITY, f32::min),
    );
    let max = Point::new(
        points
            .iter()
            .map(|p| p.point.x)
            .fold(f32::NEG_INFINITY, f32::max),
        points
            .iter()
            .map(|p| p.point.y)
            .fold(f32::NEG_INFINITY, f32::max),
    );
    let path = path(*tool, (max.x - min.x) as f64, (max.y - min.y) as f64)?;
    let drawable = Generator::new(Config::default()).path(
        &path,
        Some(Options {
            roughness: Some(0.),
            stroke_width: Some(0.),
            preserve_vertices: Some(true),
            disable_multi_stroke: Some(true),
            ..Default::default()
        }),
    );
    fn cubic(a: Point, b: Point, c: Point, d: Point, out: &mut Vec<Point>, depth: u8) {
        if depth >= 16
            || super::point_segment_distance(b, a, d).max(super::point_segment_distance(c, a, d))
                <= 0.01
        {
            out.push(d);
            return;
        }
        let mid = |a: Point, b: Point| Point::new((a.x + b.x) / 2., (a.y + b.y) / 2.);
        let ab = mid(a, b);
        let bc = mid(b, c);
        let cd = mid(c, d);
        let abc = mid(ab, bc);
        let bcd = mid(bc, cd);
        let m = mid(abc, bcd);
        cubic(a, ab, abc, m, out, depth + 1);
        cubic(m, bcd, cd, d, out, depth + 1);
    }
    let mut result = Vec::new();
    let at = |data: &[f64], i| Point::new(min.x + data[i] as f32, min.y + data[i + 1] as f32);
    for set in drawable
        .sets
        .iter()
        .filter(|s| s.set_type == OpSetType::Path)
    {
        for op in &set.ops {
            match op.op {
                OpType::Move | OpType::LineTo => {
                    let p = at(&op.data, 0);
                    if result
                        .last()
                        .is_none_or(|previous: &Point| previous.distance(p) > 0.0001)
                    {
                        result.push(p);
                    }
                }
                OpType::BCurveTo => {
                    let start = result.last().copied().unwrap_or(min);
                    cubic(
                        start,
                        at(&op.data, 0),
                        at(&op.data, 2),
                        at(&op.data, 4),
                        &mut result,
                        0,
                    );
                }
            }
        }
    }
    if let Some(first) = result.first().copied()
        && result.last() != Some(&first)
    {
        result.push(first);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::{Board, Engine},
        model::{Appearance, Content, Element, Fade, FillStyle, Point, Sample},
    };
    use std::sync::Arc;
    #[test]
    fn rounded_filled_shapes_do_not_pick_or_erase_their_transparent_corners() {
        for (tool, corner) in [
            (Tool::Rectangle, Point::new(1., 1.)),
            (Tool::Diamond, Point::new(65., 0.1)),
        ] {
            for fill_style in [FillStyle::Solid, FillStyle::Hachure] {
                let element = Arc::new(Element {
                    content: Content::Stroke {
                        tool,
                        points: vec![
                            Sample::new(Point::new(0., 0.), None),
                            Sample::new(Point::new(128., 128.), None),
                        ],
                        ink: None,
                    },
                    color: [0, 0, 0],
                    width: 2.,
                    fade: Fade::Off,
                    created: 0.,
                    appearance: Appearance {
                        rounded: true,
                        roughness: 0.,
                        seed: 42,
                        fill: Some([0, 0, 0]),
                        fill_style,
                        ..Default::default()
                    },
                });
                let mut engine = Engine::default();
                engine.boards.insert(
                    "test".into(),
                    Board {
                        elements: vec![element],
                    },
                );
                assert!(engine.pick("test", corner, 0.).is_none(), "{tool:?} corner");
                assert!(
                    engine.pick("test", Point::new(64., 64.), 0.).is_some(),
                    "{tool:?} center"
                );
                engine.begin("test");
                engine.erase("test", corner, corner, 0.);
                engine.commit();
                assert_eq!(
                    engine.boards["test"].elements.len(),
                    1,
                    "{tool:?} transparent corner erased mark"
                );
                engine.begin("test");
                engine.erase("test", Point::new(64., 64.), Point::new(64., 64.), 0.);
                engine.commit();
                assert!(engine.boards["test"].elements.is_empty());
            }
        }
    }
}
