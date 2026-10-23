//! Convert SVG-style dashed curves to shared native geometry for paint and hits.
use rough_rs::{Op, OpSet, OpSetType, OpType};
use tiny_skia_path::{PathBuilder, PathSegment, StrokeDash};

#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
pub fn stroke_ops(set: &OpSet, dash: Option<&[f64]>, scale: f32) -> Vec<Op> {
    let Some(dash) = dash.filter(|_| set.set_type == OpSetType::Path) else {
        return set.ops.clone();
    };
    let Some(dash) = StrokeDash::new(dash.iter().map(|v| *v as f32).collect(), 0.) else {
        return Vec::new();
    };
    let mut builder = PathBuilder::new();
    for op in &set.ops {
        let d = &op.data;
        match op.op {
            OpType::Move => builder.move_to(d[0] as f32, d[1] as f32),
            OpType::LineTo => builder.line_to(d[0] as f32, d[1] as f32),
            OpType::BCurveTo => builder.cubic_to(
                d[0] as f32,
                d[1] as f32,
                d[2] as f32,
                d[3] as f32,
                d[4] as f32,
                d[5] as f32,
            ),
        }
    }
    let Some(path) = builder.finish().and_then(|p| p.dash(&dash, scale.max(1.))) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    let mut current = [0.; 2];
    let mut start = [0.; 2];
    for segment in path.segments() {
        let (kind, data) = match segment {
            PathSegment::MoveTo(p) => {
                start = [p.x, p.y];
                (OpType::Move, vec![p.x, p.y])
            }
            PathSegment::LineTo(p) => (OpType::LineTo, vec![p.x, p.y]),
            PathSegment::QuadTo(c, p) => (
                OpType::BCurveTo,
                vec![
                    current[0] + 2. / 3. * (c.x - current[0]),
                    current[1] + 2. / 3. * (c.y - current[1]),
                    p.x + 2. / 3. * (c.x - p.x),
                    p.y + 2. / 3. * (c.y - p.y),
                    p.x,
                    p.y,
                ],
            ),
            PathSegment::CubicTo(a, b, p) => (OpType::BCurveTo, vec![a.x, a.y, b.x, b.y, p.x, p.y]),
            PathSegment::Close => (OpType::LineTo, start.to_vec()),
        };
        current = [data[data.len() - 2], data[data.len() - 1]];
        result.push(Op::new(
            kind,
            data.into_iter().map(f64::from).collect::<Vec<_>>(),
        ));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_intervals_restart_on_each_subpath_and_leave_real_gaps() {
        let set = OpSet {
            set_type: OpSetType::Path,
            ops: vec![
                Op::new(OpType::Move, vec![0., 0.]),
                Op::new(OpType::LineTo, vec![40., 0.]),
                Op::new(OpType::Move, vec![0., 20.]),
                Op::new(OpType::LineTo, vec![40., 20.]),
            ],
            size: None,
            path: None,
        };
        let ops = stroke_ops(&set, Some(&[8., 10.]), 1.);
        let moves: Vec<_> = ops.iter().filter(|o| o.op == OpType::Move).collect();
        assert_eq!(moves.len(), 6);
        for (op, expected) in moves.iter().zip([
            [0., 0.],
            [18., 0.],
            [36., 0.],
            [0., 20.],
            [18., 20.],
            [36., 20.],
        ]) {
            for (actual, expected) in op.data.iter().zip(expected) {
                assert!((actual - expected).abs() < 0.001);
            }
        }
        assert_eq!(stroke_ops(&set, None, 1.).len(), set.ops.len());
        let fill = OpSet {
            set_type: OpSetType::FillPath,
            ..set
        };
        assert_eq!(
            stroke_ops(&fill, Some(&[8., 10.]), 1.).len(),
            fill.ops.len()
        );
    }
}
