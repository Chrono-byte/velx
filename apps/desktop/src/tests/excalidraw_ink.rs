use crate::{
    engine::Engine,
    geometry::stroke_geometry,
    model::{Content, Element, Fade, InkOptions, Point, Sample, Tool},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Reference {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    width: f32,
    precise: bool,
    pressure: bool,
    input: Vec<[f32; 3]>,
    outline: Vec<[f32; 2]>,
}

#[test]
fn pen_outlines_and_eraser_hits_match_excalidraw_reference_libraries() {
    let reference: Reference =
        serde_json::from_str(include_str!("fixtures/excalidraw-ink.json")).unwrap();
    for case in reference.cases {
        let samples: Vec<_> = case
            .input
            .iter()
            .map(|[x, y, p]| Sample::new(Point::new(*x, *y), Some(*p)))
            .collect();
        let actual = stroke_geometry(
            &samples,
            case.width,
            false,
            Some(InkOptions {
                pressure: case.pressure,
                simulate_pressure: !case.precise,
                precise: case.precise,
            }),
        );
        assert_eq!(
            actual.outline.len(),
            case.outline.len(),
            "{} outline length",
            case.name
        );
        for (i, (actual, [x, y])) in actual.outline.iter().zip(&case.outline).enumerate() {
            assert!(
                (actual.x - x).abs() < 0.001 && (actual.y - y).abs() < 0.001,
                "{} point {i}: {actual:?} != [{x},{y}]",
                case.name
            );
        }
        let curves: Vec<_> = actual.curves().collect();
        for &(from, control, to) in curves.iter().step_by(17) {
            let at = Point::new(
                (from.x + 2.0 * control.x + to.x) / 4.0,
                (from.y + 2.0 * control.y + to.y) / 4.0,
            );
            let mut engine = Engine::default();
            engine.add(
                "screen",
                Element {
                    content: Content::Stroke {
                        tool: Tool::Pen,
                        points: samples.clone(),
                        ink: Some(InkOptions {
                            pressure: case.pressure,
                            simulate_pressure: !case.precise,
                            precise: case.precise,
                        }),
                    },
                    color: [255, 0, 0],
                    width: case.width,
                    fade: Fade::Off,
                    created: 0.0,
                    appearance: Default::default(),
                },
            );
            engine.erase("screen", at, at, 0.1);
            assert!(
                engine.boards["screen"].elements.is_empty(),
                "{} missed ink at {at:?}",
                case.name
            );
        }
    }
}
