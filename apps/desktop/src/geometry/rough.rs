//! Native seeded rough.js geometry. Options follow Excalidraw shape.ts.
use super::arrowheads::{self, HeadShape};
use crate::model::{Content, Element, FillStyle, Point, Tool};
use rough_rs::{Config, Drawable, Generator, Options};

struct RoughBody {
    origin: Point,
    drawable: Drawable,
    options: Options,
    points: Vec<[f64; 2]>,
}

pub fn rough_drawable(element: &Element) -> Option<(Point, Drawable)> {
    rough_body(element).map(|body| (body.origin, body.drawable))
}
#[cfg(test)]
pub fn rough_sets(element: &Element) -> Option<(Point, Vec<rough_rs::OpSet>)> {
    rough_drawable(element).map(|(origin, drawable)| (origin, drawable.sets))
}
fn rough_body(element: &Element) -> Option<RoughBody> {
    let Content::Stroke { tool, points, .. } = &element.content else {
        return None;
    };
    if !matches!(
        tool,
        Tool::Rectangle | Tool::Diamond | Tool::Ellipse | Tool::Line | Tool::Arrow
    ) || points.len() < 2
        || element.appearance.fill_only
    {
        return None;
    }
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
    let (w, h) = ((max.x - min.x) as f64, (max.y - min.y) as f64);
    let max_size = w.max(h);
    let min_size = w.min(h);
    let roughness = element.appearance.roughness as f64;
    let roughness = if (min_size >= 20. && max_size >= 50.)
        || (element.appearance.rounded && min_size >= 15.)
        || (matches!(tool, Tool::Line | Tool::Arrow) && max_size >= 50.)
    {
        roughness
    } else {
        (roughness / if max_size < 10. { 3. } else { 2. }).min(2.5)
    };
    let options = Options {
        seed: Some(element.appearance.seed.max(1)),
        roughness: Some(roughness),
        stroke_width: Some(element.appearance.stroke_style.width(element.width) as f64),
        stroke_line_dash: element.appearance.stroke_style.dash(element.width),
        disable_multi_stroke: Some(
            element.appearance.stroke_style != crate::model::StrokeStyle::Solid,
        ),
        stroke: Some("#000000".into()),
        fill: if *tool == Tool::Arrow || (*tool == Tool::Line && !super::path_is_loop(points)) {
            None
        } else {
            element.appearance.fill.map(|_| "#000000".into())
        },
        fill_style: Some(match element.appearance.fill_style {
            FillStyle::Solid => rough_rs::FillStyle::Solid,
            FillStyle::Hachure => rough_rs::FillStyle::Hachure,
            FillStyle::CrossHatch => rough_rs::FillStyle::CrossHatch,
            FillStyle::Zigzag => rough_rs::FillStyle::Zigzag,
        }),
        fill_weight: Some(element.width as f64 / 2.),
        hachure_gap: Some(element.width as f64 * 4.),
        curve_fitting: (*tool == Tool::Ellipse).then_some(1.),
        preserve_vertices: Some(
            element.appearance.roughness < 2.
                || (element.appearance.rounded && matches!(tool, Tool::Rectangle | Tool::Diamond)),
        ),
        ..Default::default()
    };
    let generator = Generator::new(Config::default());
    let local_points: Vec<_> = points
        .iter()
        .map(|s| [(s.point.x - min.x) as f64, (s.point.y - min.y) as f64])
        .collect();
    let rounded_path = element
        .appearance
        .rounded
        .then(|| super::rounded::path(*tool, w, h))
        .flatten();
    let drawable = if let Some(path) = rounded_path {
        generator.path(&path, Some(options.clone()))
    } else {
        match tool {
            Tool::Rectangle => generator.rectangle(0., 0., w, h, Some(options.clone())),
            Tool::Diamond => generator.polygon(
                &[
                    [(w / 2.).floor() + 1., 0.],
                    [w, (h / 2.).floor() + 1.],
                    [(w / 2.).floor() + 1., h],
                    [0., (h / 2.).floor() + 1.],
                ],
                Some(options.clone()),
            ),
            Tool::Ellipse => generator.ellipse(w / 2., h / 2., w, h, Some(options.clone())),
            _ => {
                if element.appearance.rounded {
                    generator.curve(&local_points, Some(options.clone()))
                } else if options.fill.is_some() {
                    generator.polygon(&local_points, Some(options.clone()))
                } else {
                    generator.linear_path(&local_points, Some(options.clone()))
                }
            }
        }
    };
    Some(RoughBody {
        origin: min,
        drawable,
        options,
        points: local_points,
    })
}

fn heads_for_body(element: &Element, body: &RoughBody) -> Vec<HeadShape> {
    let mut shapes = Vec::new();
    if !matches!(
        element.content,
        Content::Stroke {
            tool: Tool::Arrow,
            ..
        }
    ) {
        return shapes;
    }
    let generator = Generator::new(Config::default());
    for (start, head) in [
        (true, element.appearance.start_head),
        (false, element.appearance.end_head),
    ] {
        if let Some(head) = head {
            shapes.extend(arrowheads::shapes(
                &arrowheads::HeadInput {
                    points: &body.points,
                    body: &body.drawable,
                    width: element.width as f64,
                    curved: element.appearance.rounded,
                    stroke_style: element.appearance.stroke_style,
                },
                start,
                head,
                &generator,
                &body.options,
            ));
        }
    }
    shapes
}
pub fn arrowhead_shapes(element: &Element) -> Option<(Point, Vec<HeadShape>)> {
    if !matches!(
        element.content,
        Content::Stroke {
            tool: Tool::Arrow,
            ..
        }
    ) {
        return None;
    }
    let body = rough_body(element)?;
    Some((body.origin, heads_for_body(element, &body)))
}

pub struct RoughGeometry {
    pub strokes: Vec<Vec<Point>>,
    pub fills: Vec<Vec<Point>>,
    pub stroke_width: f32,
}
#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
pub fn rough_paths(element: &Element) -> Option<RoughGeometry> {
    use rough_rs::{OpSetType, OpType};
    let body = rough_body(element)?;
    let heads = heads_for_body(element, &body);
    let offset = body.origin;
    let stroke_width = body.drawable.options.stroke_width as f32;
    let mut sets: Vec<_> = body
        .drawable
        .sets
        .into_iter()
        .map(|set| {
            let dash = body.drawable.options.stroke_line_dash.as_deref();
            let ops = super::dash::stroke_ops(&set, dash, 1.);
            (set.set_type, ops)
        })
        .collect();
    for head in heads {
        for set in &head.drawable.sets {
            sets.push((
                set.set_type,
                super::dash::stroke_ops(set, head.drawable.options.stroke_line_dash.as_deref(), 1.),
            ));
        }
    }
    let point = |data: &[f64], i: usize| {
        Point::new(offset.x + data[i] as f32, offset.y + data[i + 1] as f32)
    };
    fn cubic(a: Point, b: Point, c: Point, d: Point, out: &mut Vec<Point>, depth: u8) {
        let flat =
            super::point_segment_distance(b, a, d).max(super::point_segment_distance(c, a, d));
        if depth == 12 || flat <= 0.025 {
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
    let mut result = RoughGeometry {
        strokes: Vec::new(),
        fills: Vec::new(),
        stroke_width,
    };
    for (set_type, ops) in sets
        .iter()
        .filter(|(set_type, _)| matches!(set_type, OpSetType::Path | OpSetType::FillPath))
    {
        let target = if *set_type == OpSetType::FillPath {
            &mut result.fills
        } else {
            &mut result.strokes
        };
        let mut path = Vec::new();
        for op in ops {
            match op.op {
                OpType::Move => {
                    if !path.is_empty() {
                        target.push(std::mem::take(&mut path));
                    }
                    path.push(point(&op.data, 0));
                }
                OpType::LineTo => path.push(point(&op.data, 0)),
                OpType::BCurveTo => {
                    let start = path.last().copied().unwrap_or(offset);
                    cubic(
                        start,
                        point(&op.data, 0),
                        point(&op.data, 2),
                        point(&op.data, 4),
                        &mut path,
                        0,
                    );
                }
            }
        }
        if !path.is_empty() {
            if *set_type == OpSetType::FillPath && path.first() != path.last() {
                path.push(path[0]);
            }
            target.push(path);
        }
    }
    Some(result)
}
