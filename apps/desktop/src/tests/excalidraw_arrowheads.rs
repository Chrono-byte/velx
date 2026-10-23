use crate::{
    geometry::{arrowhead_shapes, rough_drawable},
    model::{Appearance, Arrowhead, Content, Element, Fade, Point, Sample, StrokeStyle, Tool},
};
use rough_rs::{OpSet, OpSetType, OpType};
use serde::Deserialize;

#[derive(Deserialize)]
struct References {
    revision: String,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    stroke_style: StrokeStyle,
    body_width: f64,
    body_dash: Option<Vec<f64>>,
    name: String,
    points: Vec<[f32; 2]>,
    roughness: f32,
    width: f32,
    seed: u64,
    rounded: bool,
    head: Arrowhead,
    start: bool,
    body: Vec<ReferenceSet>,
    shapes: Vec<ReferenceShape>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceShape {
    background_fill: bool,
    width: f64,
    dash: Option<Vec<f64>>,
    sets: Vec<ReferenceSet>,
}
#[derive(Deserialize)]
struct ReferenceSet {
    r#type: String,
    ops: Vec<ReferenceOp>,
}
#[derive(Deserialize)]
struct ReferenceOp {
    op: String,
    data: Vec<f64>,
}
fn compare_sets(actual: &[OpSet], expected: &[ReferenceSet], origin: Point, name: &str) {
    assert_eq!(actual.len(), expected.len(), "{name}: set count");
    for (set, reference) in actual.iter().zip(expected) {
        assert_eq!(
            match set.set_type {
                OpSetType::Path => "path",
                OpSetType::FillPath => "fillPath",
                OpSetType::FillSketch => "fillSketch",
            },
            reference.r#type,
            "{name}: set type"
        );
        assert_eq!(set.ops.len(), reference.ops.len(), "{name}: op count");
        for (i, (op, reference)) in set.ops.iter().zip(&reference.ops).enumerate() {
            assert_eq!(
                match op.op {
                    OpType::Move => "move",
                    OpType::LineTo => "lineTo",
                    OpType::BCurveTo => "bcurveTo",
                },
                reference.op,
                "{name}: op {i}"
            );
            assert_eq!(op.data.len(), reference.data.len());
            for (j, (actual, expected)) in op.data.iter().zip(&reference.data).enumerate() {
                let actual = actual
                    + if j % 2 == 0 {
                        origin.x as f64
                    } else {
                        origin.y as f64
                    };
                assert!(
                    actual.is_finite() && (actual - expected).abs() < 1e-8,
                    "{name}: op {i} coordinate {j}: {actual} != {expected}"
                );
            }
        }
    }
}
#[test]
fn all_arrowheads_and_curved_shafts_match_upstream() {
    let reference: References =
        serde_json::from_str(include_str!("fixtures/excalidraw-arrowheads.json")).unwrap();
    assert_eq!(
        reference.revision,
        "b7de45e88111f5680ae4bb3c3f3541c7d3b279fe"
    );
    assert_eq!(reference.cases.len(), 840);
    for case in reference.cases {
        let element = Element {
            content: Content::Stroke {
                tool: Tool::Arrow,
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
                stroke_style: case.stroke_style,
                roughness: case.roughness,
                rounded: case.rounded,
                start_head: case.start.then_some(case.head),
                end_head: (!case.start).then_some(case.head),
                ..Default::default()
            },
        };
        let (origin, body) = rough_drawable(&element).unwrap();
        assert_eq!(
            body.options.stroke_width, case.body_width,
            "{} width",
            case.name
        );
        assert_eq!(
            body.options.stroke_line_dash, case.body_dash,
            "{} dash",
            case.name
        );
        compare_sets(
            &body.sets,
            &case.body,
            origin,
            &format!("{} body", case.name),
        );
        let (origin, actual) = arrowhead_shapes(&element).unwrap();
        assert_eq!(actual.len(), case.shapes.len(), "{} head count", case.name);
        for (i, (shape, reference)) in actual.iter().zip(&case.shapes).enumerate() {
            assert_eq!(
                shape.drawable.options.stroke_width, reference.width,
                "{} head width",
                case.name
            );
            assert_eq!(
                shape.drawable.options.stroke_line_dash, reference.dash,
                "{} head dash",
                case.name
            );
            assert_eq!(
                shape.background_fill, reference.background_fill,
                "{} fill role {i}",
                case.name
            );
            compare_sets(
                &shape.drawable.sets,
                &reference.sets,
                origin,
                &format!("{} head {i}", case.name),
            );
        }
    }
}

#[test]
fn rounded_rectangles_and_diamonds_match_upstream_seeded_paths() {
    use crate::model::{FillStyle, StrokeStyle};
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        name: String,
        tool: Tool,
        width: f32,
        height: f32,
        roughness: f32,
        stroke_style: StrokeStyle,
        fill_style: Option<FillStyle>,
        sets: Vec<ReferenceSet>,
    }
    #[derive(Deserialize)]
    struct Reference {
        revision: String,
        cases: Vec<Case>,
    }
    let reference: Reference =
        serde_json::from_str(include_str!("fixtures/excalidraw-rounded.json")).unwrap();
    assert_eq!(
        reference.revision,
        "b7de45e88111f5680ae4bb3c3f3541c7d3b279fe"
    );
    assert_eq!(reference.cases.len(), 450);
    for case in reference.cases {
        let element = Element {
            content: Content::Stroke {
                tool: case.tool,
                points: vec![
                    Sample::new(Point::new(0., 0.), None),
                    Sample::new(Point::new(case.width, case.height), None),
                ],
                ink: None,
            },
            color: [0, 0, 0],
            width: 2.,
            fade: Fade::Off,
            created: 0.,
            appearance: Appearance {
                seed: 42,
                roughness: case.roughness,
                rounded: true,
                stroke_style: case.stroke_style,
                fill: case.fill_style.map(|_| [0, 0, 0]),
                fill_style: case.fill_style.unwrap_or(FillStyle::Solid),
                ..Default::default()
            },
        };
        let (origin, actual) = rough_drawable(&element).unwrap();
        compare_sets(&actual.sets, &case.sets, origin, &case.name);
    }
}
