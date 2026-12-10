use crate::{
    geometry::{laser_outline, paths},
    model::{Point, Sample, Tool},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct References {
    revision: String,
    laser: Vec<Laser>,
    diamonds: Vec<Diamond>,
    recognition: Vec<Recognition>,
    rough: Vec<Rough>,
}
#[derive(Deserialize)]
struct Laser {
    name: String,
    samples: Vec<[f64; 3]>,
    now: f64,
    zoom: f32,
    outline: Vec<[f32; 2]>,
}
#[derive(Deserialize)]
struct Diamond {
    width: f32,
    height: f32,
    points: Vec<f32>,
}

#[test]
#[allow(
    clippy::cast_possible_truncation,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API."
)]
fn laser_and_diamond_geometry_match_pinned_upstream() {
    let reference: References =
        serde_json::from_str(include_str!("fixtures/excalidraw-tools.json")).unwrap();
    assert_eq!(
        reference.revision,
        "b7de45e88111f5680ae4bb3c3f3541c7d3b279fe"
    );
    for case in reference.laser {
        let samples: Vec<_> = case
            .samples
            .iter()
            .map(|[x, y, t]| (Point::new(*x as f32, *y as f32), *t))
            .collect();
        let actual = laser_outline(&samples, case.now, case.zoom);
        assert_eq!(
            actual.len(),
            case.outline.len(),
            "{} outline length",
            case.name
        );
        for (i, (actual, [x, y])) in actual.iter().zip(case.outline).enumerate() {
            assert!(
                actual.finite() && (actual.x - x).abs() < 0.003 && (actual.y - y).abs() < 0.003,
                "{} vertex {i}: {actual:?} != [{x},{y}]",
                case.name
            );
        }
    }
    for case in reference.diamonds {
        let actual = paths(
            Tool::Diamond,
            &[
                Sample::new(Point::default(), None),
                Sample::new(Point::new(case.width, case.height), None),
            ],
            2.,
        );
        let expected: Vec<_> = case
            .points
            .as_chunks::<2>()
            .0
            .iter()
            .map(|xy| Point::new(xy[0], xy[1]))
            .collect();
        assert_eq!(&actual[0][..4], expected.as_slice());
        assert_eq!(actual[0][0], actual[0][4]);
    }
}

#[derive(Deserialize)]
struct Recognition {
    name: String,
    points: Vec<[f32; 2]>,
    zoom: f32,
    tool: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rough {
    name: String,
    tool: String,
    width: f32,
    height: f32,
    stroke_width: f32,
    seed: u64,
    roughness: f32,
    fill_style: String,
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
#[test]
fn shape_recognition_and_seeded_rough_drawing_match_upstream() {
    use crate::model::{Appearance, Content, Element, Fade, FillStyle};
    let reference: References =
        serde_json::from_str(include_str!("fixtures/excalidraw-tools.json")).unwrap();
    for case in reference.recognition {
        let samples: Vec<_> = case
            .points
            .iter()
            .map(|[x, y]| Sample::new(Point::new(*x, *y), None))
            .collect();
        let (actual, _) = crate::geometry::recognize(&samples, case.zoom);
        let expected = match case.tool.as_str() {
            "rectangle" => Tool::Rectangle,
            "diamond" => Tool::Diamond,
            "ellipse" => Tool::Ellipse,
            "arrow" => Tool::Arrow,
            "line" => Tool::Line,
            _ => Tool::Pen,
        };
        assert_eq!(actual, expected, "{}", case.name);
    }
    for case in reference.rough {
        let tool = match case.tool.as_str() {
            "rectangle" => Tool::Rectangle,
            "diamond" => Tool::Diamond,
            "ellipse" => Tool::Ellipse,
            _ => Tool::Line,
        };
        let points = if tool == Tool::Line {
            vec![
                Point::default(),
                Point::new(case.width, 0.),
                Point::new(case.width, case.height),
                Point::new(0., case.height),
                Point::default(),
            ]
        } else {
            vec![Point::default(), Point::new(case.width, case.height)]
        };
        let element = Element {
            content: Content::Stroke {
                tool,
                points: points.into_iter().map(|p| Sample::new(p, None)).collect(),
                ink: None,
            },
            color: [0, 0, 0],
            width: case.stroke_width,
            fade: Fade::Off,
            created: 0.,
            appearance: Appearance {
                seed: case.seed,
                roughness: case.roughness,
                fill: Some([0, 0, 0]),
                fill_style: match case.fill_style.as_str() {
                    "solid" => FillStyle::Solid,
                    "cross-hatch" => FillStyle::CrossHatch,
                    "zigzag" => FillStyle::Zigzag,
                    _ => FillStyle::Hachure,
                },
                ..Default::default()
            },
        };
        let (_, actual) = crate::geometry::rough_sets(&element).unwrap();
        assert_eq!(actual.len(), case.sets.len(), "{} set count", case.name);
        for (set, expected) in actual.iter().zip(&case.sets) {
            assert_eq!(
                match set.set_type {
                    rough_rs::OpSetType::Path => "path",
                    rough_rs::OpSetType::FillPath => "fillPath",
                    rough_rs::OpSetType::FillSketch => "fillSketch",
                },
                expected.r#type,
                "{} set type",
                case.name
            );
            assert_eq!(set.ops.len(), expected.ops.len(), "{} op count", case.name);
            for (i, (op, expected)) in set.ops.iter().zip(&expected.ops).enumerate() {
                assert_eq!(
                    match op.op {
                        rough_rs::OpType::Move => "move",
                        rough_rs::OpType::LineTo => "lineTo",
                        rough_rs::OpType::BCurveTo => "bcurveTo",
                    },
                    expected.op,
                    "{} operation {i}",
                    case.name
                );
                assert_eq!(op.data.len(), expected.data.len());
                for (actual, expected) in op.data.iter().zip(&expected.data) {
                    assert!(
                        (actual - expected).abs() < 1e-8,
                        "{} operation {i}: {actual} != {expected}",
                        case.name
                    );
                }
            }
        }
    }
}
