//! Excalidraw bounds.ts/shape.ts arrowheads, pinned at b7de45e8 (MIT).
//! Calculations stay in f64, including the sampled rough-curve tangent.
use crate::model::{Arrowhead, StrokeStyle};
use rough_rs::{Drawable, Generator, Op, OpSet, OpSetType, OpType, Options};

type P = [f64; 2];
const INNER_BAR: f64 = -0.5;
const MANY_BAR: f64 = -0.25;
const ZERO_OFFSET: f64 = 1.5;
const ZERO_SCALE: f64 = 0.8;

pub struct HeadShape {
    pub drawable: Drawable,
    pub background_fill: bool,
}
#[derive(Clone, Copy)]
struct Corner {
    length: f64,
    previous_length: f64,
    turn: f64,
}
fn distance(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn rotate(p: P, center: P, radians: f64) -> P {
    let x = p[0] - center[0];
    let y = p[1] - center[1];
    [
        x * radians.cos() - y * radians.sin() + center[0],
        x * radians.sin() + y * radians.cos() + center[1],
    ]
}
fn size(head: Arrowhead) -> f64 {
    match head {
        Arrowhead::Arrow => 25.,
        Arrowhead::Diamond | Arrowhead::DiamondOutline => 12.,
        Arrowhead::CardinalityMany
        | Arrowhead::CardinalityOneOrMany
        | Arrowhead::CardinalityZeroOrMany => 15.,
        Arrowhead::CardinalityOne
        | Arrowhead::CardinalityExactlyOne
        | Arrowhead::CardinalityZeroOrOne => 20.,
        _ => 15.,
    }
}
fn angle(head: Arrowhead, drawn_size: f64) -> f64 {
    match head {
        Arrowhead::Bar => 90.,
        Arrowhead::Arrow => 20. + 10. * ((25. - drawn_size) / 15.).clamp(0., 1.),
        _ => 25.,
    }
}
fn corner(points: &[P], start: bool) -> Option<Corner> {
    if points.len() < 3 {
        return None;
    }
    let [tip, corner, prev] = if start {
        [points[0], points[1], points[2]]
    } else {
        [
            points[points.len() - 1],
            points[points.len() - 2],
            points[points.len() - 3],
        ]
    };
    let length = distance(tip, corner);
    let previous_length = distance(corner, prev);
    if length == 0. || previous_length == 0. {
        return None;
    }
    let dot =
        (tip[0] - corner[0]) * (corner[0] - prev[0]) + (tip[1] - corner[1]) * (corner[1] - prev[1]);
    Some(Corner {
        length,
        previous_length,
        turn: (dot / (length * previous_length)).clamp(-1., 1.).acos(),
    })
}
fn clear_sides(corner: Corner, degrees: f64, clearance: f64) -> f64 {
    let angle = degrees.to_radians();
    if corner.turn <= angle {
        return f64::INFINITY;
    }
    (corner.length * corner.turn.sin() - clearance) / (corner.turn - angle).sin()
}
fn marker_scale(marker: Arrowhead, corner: Corner, width: f64) -> f64 {
    let angle = angle(Arrowhead::CardinalityOne, size(Arrowhead::CardinalityOne)).to_radians();
    let bar = |offset: f64| {
        corner.length / (20. * (offset + angle.cos() + angle.sin() * (corner.turn / 2.).tan()))
    };
    let foot = corner.length / 15.;
    let circle = (corner.length - ((width - 2.) * ZERO_SCALE) / 2. - width)
        / (15. * (ZERO_OFFSET + ZERO_SCALE / 2.));
    match marker {
        Arrowhead::CardinalityOne => 1_f64.min(bar(0.)),
        Arrowhead::CardinalityMany => 1_f64.min(foot),
        Arrowhead::CardinalityOneOrMany => 1_f64.min(foot).min(bar(MANY_BAR)),
        Arrowhead::CardinalityExactlyOne => 1_f64.min(bar(INNER_BAR)).min(bar(0.)),
        Arrowhead::CardinalityZeroOrOne => 1_f64.min(circle).min(bar(INNER_BAR)),
        Arrowhead::CardinalityZeroOrMany => 1_f64.min(foot).min(circle),
        _ => 1.,
    }
}
fn beyond_segment(
    points: &[P],
    start: bool,
    head: Arrowhead,
    marker: Arrowhead,
    width: f64,
    curved: bool,
) -> f64 {
    let Some(corner) = corner(points, start) else {
        return 0.;
    };
    if marker.cardinality() {
        return if curved {
            0.
        } else {
            size(head) * marker_scale(marker, corner, width)
        };
    }
    let max_size = (corner.length + corner.previous_length) / 2.;
    if matches!(head, Arrowhead::Circle | Arrowhead::CircleOutline) {
        return max_size;
    }
    if curved {
        return 0.;
    }
    match head {
        Arrowhead::Bar => max_size.min(corner.length / (corner.turn / 2.).tan()),
        Arrowhead::Diamond | Arrowhead::DiamondOutline => corner.length / 2.,
        Arrowhead::Triangle | Arrowhead::TriangleOutline => {
            max_size.min(clear_sides(corner, angle(head, size(head)), 0.))
        }
        Arrowhead::Arrow => {
            let legible = size(head) / 2.;
            legible
                .min(max_size)
                .min(clear_sides(corner, angle(head, legible), width))
                .min(clear_sides(corner, angle(head, 0.), width))
        }
        _ => 0.,
    }
}

/// Return the upstream point payload (circle diameter, three points, or a diamond).
/// `marker` is the composite marker; `head` can be one part of that marker.
#[derive(Clone, Copy)]
pub(super) struct HeadInput<'a> {
    pub points: &'a [P],
    pub body: &'a Drawable,
    pub width: f64,
    pub curved: bool,
    pub stroke_style: StrokeStyle,
}
fn head_points(
    input: &HeadInput<'_>,
    start: bool,
    head: Arrowhead,
    marker: Arrowhead,
    offset: f64,
) -> Option<Vec<f64>> {
    let HeadInput {
        points,
        body,
        width,
        curved,
        ..
    } = *input;
    let ops = &body
        .sets
        .iter()
        .find(|s| s.set_type == OpSetType::Path)
        .or_else(|| body.sets.first())?
        .ops;
    if ops.len() < 2 || points.len() < 2 {
        return None;
    }
    let index = if start { 1 } else { ops.len() - 1 };
    let data = &ops[index].data;
    if data.len() != 6 {
        return None;
    }
    let p3 = [data[4], data[5]];
    let p2 = [data[2], data[3]];
    let p1 = [data[0], data[1]];
    let prev = &ops[index - 1];
    let p0 = match prev.op {
        OpType::Move => [prev.data[0], prev.data[1]],
        OpType::BCurveTo => [prev.data[4], prev.data[5]],
        _ => [0., 0.],
    };
    let equation = |i: usize| {
        0.7_f64.powi(3) * p3[i]
            + 3. * 0.3 * 0.7_f64.powi(2) * p2[i]
            + 3. * 0.3_f64.powi(2) * 0.7 * p1[i]
            + p0[i] * 0.3_f64.powi(3)
    };
    let tip = if start { p0 } else { p3 };
    let close = [equation(0), equation(1)];
    let distance = distance(tip, close);
    // Upstream discards degenerate arrows during creation. Persisted/tap input
    // still needs to be safe before the element is finalized.
    if !distance.is_finite() || distance <= f64::EPSILON {
        return None;
    }
    let normal = [
        (tip[0] - close[0]) / distance,
        (tip[1] - close[1]) / distance,
    ];
    let (point, previous) = if start {
        (points[0], points[1])
    } else {
        (points[points.len() - 1], points[points.len() - 2])
    };
    let length = (point[0] - previous[0]).hypot(point[1] - previous[1]);
    let full_size = size(head);
    let multiplier = if matches!(head, Arrowhead::Diamond | Arrowhead::DiamondOutline) {
        0.25
    } else {
        0.5
    };
    let mut drawn_size = full_size.min(length * multiplier);
    if drawn_size < full_size {
        drawn_size = full_size
            .min(drawn_size.max(beyond_segment(points, start, head, marker, width, curved)));
    }
    let target = [
        tip[0] - normal[0] * drawn_size * offset,
        tip[1] - normal[1] * drawn_size * offset,
    ];
    let side = [
        target[0] - normal[0] * drawn_size,
        target[1] - normal[1] * drawn_size,
    ];
    if matches!(head, Arrowhead::Circle | Arrowhead::CircleOutline) {
        return Some(vec![
            target[0],
            target[1],
            (side[1] - target[1]).hypot(side[0] - target[0]) + width - 2.,
        ]);
    }
    let radians = angle(head, drawn_size).to_radians();
    if matches!(
        head,
        Arrowhead::CardinalityMany | Arrowhead::CardinalityOneOrMany
    ) {
        let a = rotate(target, side, -radians);
        let b = rotate(target, side, radians);
        return Some(vec![side[0], side[1], a[0], a[1], b[0], b[1]]);
    }
    let a = rotate(side, target, -radians);
    let b = rotate(side, target, radians);
    if matches!(head, Arrowhead::Diamond | Arrowhead::DiamondOutline) {
        let other = if start {
            rotate(
                [target[0] + drawn_size * 2., target[1]],
                target,
                (previous[1] - target[1]).atan2(previous[0] - target[0]),
            )
        } else {
            rotate(
                [target[0] - drawn_size * 2., target[1]],
                target,
                (target[1] - previous[1]).atan2(target[0] - previous[0]),
            )
        };
        return Some(vec![
            target[0], target[1], a[0], a[1], other[0], other[1], b[0], b[1],
        ]);
    }
    Some(vec![target[0], target[1], a[0], a[1], b[0], b[1]])
}
fn fill_outline(mut outline: Drawable, background_fill: bool) -> HeadShape {
    let ops = outline
        .sets
        .iter()
        .flat_map(|s| s.ops.iter())
        .enumerate()
        .map(|(index, op)| {
            if index > 0 && op.op == OpType::Move {
                Op::new(OpType::LineTo, op.data.clone())
            } else {
                op.clone()
            }
        })
        .collect();
    outline.options.fill = Some(
        if background_fill {
            "#ffffff"
        } else {
            "#000000"
        }
        .into(),
    );
    outline.sets.insert(0, OpSet::new(OpSetType::FillPath, ops));
    HeadShape {
        drawable: outline,
        background_fill,
    }
}

pub(super) fn shapes(
    input: &HeadInput<'_>,
    start: bool,
    head: Arrowhead,
    generator: &Generator,
    options: &Options,
) -> Vec<HeadShape> {
    let get = |part, offset| head_points(input, start, part, head, offset);
    let line_options = || {
        let mut o = options.clone();
        o.roughness = Some(o.roughness.unwrap_or(0.).min(1.));
        o.stroke_line_dash = if input.stroke_style == StrokeStyle::Dotted {
            Some(vec![1.5, 4. + input.width])
        } else {
            None
        };
        o
    };
    let tip_lines = |part| {
        let Some(p) = get(part, 0.) else {
            return Vec::new();
        };
        vec![
            HeadShape {
                drawable: generator.line(p[2], p[3], p[0], p[1], Some(line_options())),
                background_fill: false,
            },
            HeadShape {
                drawable: generator.line(p[4], p[5], p[0], p[1], Some(line_options())),
                background_fill: false,
            },
        ]
    };
    let bar = |offset| {
        let Some(p) = get(Arrowhead::CardinalityOne, offset) else {
            return Vec::new();
        };
        vec![HeadShape {
            drawable: generator.line(p[2], p[3], p[4], p[5], Some(line_options())),
            background_fill: false,
        }]
    };
    let circle = |part, offset, scale, background_fill| {
        let Some(p) = get(part, offset) else {
            return Vec::new();
        };
        let mut o = options.clone();
        o.roughness = Some(o.roughness.unwrap_or(0.).min(0.5));
        o.disable_multi_stroke = Some(true);
        o.stroke_line_dash = None;
        vec![fill_outline(
            generator.circle(p[0], p[1], p[2] * scale, Some(o)),
            background_fill,
        )]
    };
    match head {
        Arrowhead::Circle | Arrowhead::CircleOutline => circle(head, 0., 1., head.outlined()),
        Arrowhead::Triangle
        | Arrowhead::TriangleOutline
        | Arrowhead::Diamond
        | Arrowhead::DiamondOutline => {
            let Some(p) = get(head, 0.) else {
                return Vec::new();
            };
            let mut o = options.clone();
            o.roughness = Some(o.roughness.unwrap_or(0.).min(1.));
            o.disable_multi_stroke = Some(true);
            o.preserve_vertices = Some(true);
            o.stroke_line_dash = None;
            let points: Vec<P> = p.chunks_exact(2).map(|xy| [xy[0], xy[1]]).collect();
            vec![fill_outline(
                generator.polygon(&points, Some(o)),
                head.outlined(),
            )]
        }
        Arrowhead::CardinalityOne => bar(0.),
        Arrowhead::CardinalityMany => tip_lines(head),
        Arrowhead::CardinalityOneOrMany => {
            let mut out = tip_lines(Arrowhead::CardinalityMany);
            out.extend(bar(MANY_BAR));
            out
        }
        Arrowhead::CardinalityExactlyOne => {
            let mut out = bar(INNER_BAR);
            out.extend(bar(0.));
            out
        }
        Arrowhead::CardinalityZeroOrOne => {
            let mut out = circle(Arrowhead::CircleOutline, ZERO_OFFSET, ZERO_SCALE, true);
            out.extend(bar(INNER_BAR));
            out
        }
        Arrowhead::CardinalityZeroOrMany => {
            let mut out = tip_lines(Arrowhead::CardinalityMany);
            out.extend(circle(
                Arrowhead::CircleOutline,
                ZERO_OFFSET,
                ZERO_SCALE,
                true,
            ));
            out
        }
        Arrowhead::Arrow | Arrowhead::Bar => tip_lines(head),
    }
}
