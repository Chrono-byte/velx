use epic_pen_rs::{
    engine::Engine,
    geometry::{arrow_head, paths, segment_distance},
    model::{Content, Element, Fade, Point, Sample, Size, Tool},
};

fn stroke(x: f32) -> Element {
    Element {
        content: Content::Stroke {
            ink: None,
            tool: Tool::Pen,
            points: vec![
                Sample::new(Point::new(x, 0.0), None),
                Sample::new(Point::new(x, 100.0), None),
            ],
        },
        color: [255, 0, 0],
        width: 4.0,
        fade: Fade::Off,
        created: 0.0,
    }
}

#[test]
fn matches_results_from_actual_vendor_assemblies() {
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/epic-pen-3.12.226-oracle.json")).unwrap();
    for (i, size) in Size::ALL.into_iter().enumerate() {
        assert!((size.shape_width() as f64 - oracle["widths"][i].as_f64().unwrap()).abs() < 1e-5);
        assert!((size.pen_width() as f64 - oracle["pen_widths"][i].as_f64().unwrap()).abs() < 1e-5);
        let actual = arrow_head(
            Point::new(0.0, 0.0),
            Point::new(300.0, 0.0),
            size.shape_width(),
        );
        for (j, point) in actual.into_iter().enumerate() {
            assert!((point.x as f64 - oracle["arrows"][i][j][0].as_f64().unwrap()).abs() < 3e-5);
            assert!((point.y as f64 - oracle["arrows"][i][j][1].as_f64().unwrap()).abs() < 3e-5);
        }
    }
    for (i, fade) in Fade::ALL.into_iter().enumerate() {
        match fade.timing() {
            None => assert!(oracle["fades"][i].is_null()),
            Some((hold, duration)) => {
                assert_eq!(hold, oracle["fades"][i][0].as_f64().unwrap());
                assert_eq!(duration, oracle["fades"][i][1].as_f64().unwrap());
                assert_eq!(fade.opacity(hold), 1.0);
                assert!((fade.opacity(hold + duration / 2.0) - 0.5).abs() < 1e-6);
                assert_eq!(fade.opacity(hold + duration + 0.01), 0.0);
            }
        }
    }
}

#[test]
fn fast_eraser_sweep_hits_between_input_samples_and_is_undoable() {
    let mut engine = Engine::default();
    engine.add("left", stroke(50.0));
    engine.add("left", stroke(200.0));
    engine.begin("left");
    engine.erase("left", Point::new(0.0, 50.0), Point::new(100.0, 50.0), 3.0);
    engine.commit();
    assert_eq!(engine.boards["left"].elements, vec![stroke(200.0).into()]);
    engine.undo();
    assert_eq!(engine.boards["left"].elements.len(), 2);
    engine.redo();
    assert_eq!(engine.boards["left"].elements.len(), 1);
}

#[test]
fn eraser_treats_a_long_gesture_as_one_transaction() {
    let mut engine = Engine::default();
    for x in [10.0, 30.0, 50.0] {
        engine.add("screen", stroke(x));
    }
    engine.begin("screen");
    for x in [10.0, 30.0, 50.0] {
        engine.erase("screen", Point::new(x, 50.0), Point::new(x, 50.0), 3.0);
    }
    engine.commit();
    assert!(engine.boards["screen"].elements.is_empty());
    engine.undo();
    assert_eq!(engine.boards["screen"].elements.len(), 3);
}

#[test]
fn clear_all_displays_is_one_undo_step_and_preserves_screen_coordinates() {
    let mut engine = Engine::default();
    engine.add("negative-origin", stroke(-100.0));
    engine.add("right", stroke(200.0));
    engine.clear_all();
    assert!(engine.boards.values().all(|b| b.elements.is_empty()));
    engine.undo();
    assert_eq!(
        engine.boards["negative-origin"].elements,
        vec![stroke(-100.0).into()]
    );
    assert_eq!(engine.boards["right"].elements, vec![stroke(200.0).into()]);
    engine.redo();
    assert!(engine.boards.values().all(|b| b.elements.is_empty()));
}

#[test]
fn cancelled_erasure_restores_ink_without_creating_an_undo_step() {
    let mut engine = Engine::default();
    engine.add("screen", stroke(50.0));
    engine.begin("screen");
    engine.erase(
        "screen",
        Point::new(50.0, 50.0),
        Point::new(50.0, 50.0),
        10.0,
    );
    engine.cancel();
    assert_eq!(engine.boards["screen"].elements.len(), 1);
    engine.undo();
    assert!(engine.boards["screen"].elements.is_empty());
}

#[test]
fn new_work_after_undo_discards_the_old_redo_branch() {
    let mut engine = Engine::default();
    engine.add("screen", stroke(10.0));
    engine.add("screen", stroke(20.0));
    engine.undo();
    engine.add("screen", stroke(30.0));
    assert!(!engine.can_redo());
    engine.redo();
    assert_eq!(
        engine.boards["screen"].elements,
        vec![stroke(10.0).into(), stroke(30.0).into()]
    );
}

#[test]
fn expired_ink_does_not_reappear_after_undo() {
    let mut engine = Engine::default();
    let mut fading = stroke(10.0);
    fading.fade = Fade::Shortest;
    engine.add("screen", fading);
    engine.add("screen", stroke(20.0));
    engine.prune(3.0);
    engine.undo();
    engine.prune(3.0);
    assert!(engine.boards["screen"].elements.is_empty());
}

#[test]
fn degenerate_and_crossing_geometry_has_no_nan_or_missed_intersections() {
    let p = Point::new(30.0, -5.0);
    assert_eq!(arrow_head(p, p, 4.0), [p, p]);
    assert_eq!(
        segment_distance(
            Point::new(-1.0, 0.0),
            Point::new(1.0, 0.0),
            Point::new(0.0, -1.0),
            Point::new(0.0, 1.0)
        ),
        0.0
    );
    let ellipse = paths(Tool::Ellipse, &[Sample::new(p, None)], 4.0);
    assert!(ellipse.iter().flatten().all(|p| p.finite()));
}

#[test]
fn invalid_input_cannot_poison_the_document() {
    let mut engine = Engine::default();
    let mut invalid = stroke(0.0);
    invalid.width = f32::NAN;
    engine.add("screen", invalid);
    assert!(engine.boards.is_empty());
    assert_eq!(Sample::new(Point::default(), Some(f32::NAN)).pressure, 0.5);
    assert_eq!(Sample::new(Point::default(), Some(2.0)).pressure, 1.0);
}

#[test]
fn saved_strokes_round_trip_without_losing_pressure_or_tool() {
    let mut original = stroke(0.0);
    if let Content::Stroke { tool, points, .. } = &mut original.content {
        *tool = Tool::Highlighter;
        points[0].pressure = 0.2;
    }
    let restored: Element =
        serde_json::from_str(&serde_json::to_string(&original).unwrap()).unwrap();
    assert_eq!(original, restored);
    assert!(restored.valid());
}

#[test]
fn screenshot_bounds_clip_to_monitor_and_reject_empty_or_invalid_selections() {
    use epic_pen_rs::geometry::capture_region;
    assert_eq!(
        capture_region(
            Point::new(-20.0, -20.0),
            Point::new(100.0, 100.0),
            2.0,
            1920,
            1080
        ),
        Some([0, 0, 200, 200])
    );
    assert_eq!(
        capture_region(
            Point::new(800.0, 400.0),
            Point::new(2000.0, 2000.0),
            2.0,
            1920,
            1080
        ),
        Some([1600, 800, 320, 280])
    );
    assert_eq!(
        capture_region(Point::default(), Point::default(), 1.0, 1920, 1080),
        None
    );
    assert_eq!(
        capture_region(Point::default(), Point::new(1.0, 1.0), f32::NAN, 1920, 1080),
        None
    );
}

#[test]
fn eraser_hits_the_visible_edge_of_a_pressure_widened_stroke() {
    let mut thick = stroke(50.0);
    thick.width = 20.0;
    if let Content::Stroke { points, .. } = &mut thick.content {
        for point in points {
            point.pressure = 1.0;
        }
    }
    let mut engine = Engine::default();
    engine.add("screen", thick);
    engine.begin("screen");
    engine.erase(
        "screen",
        Point::new(69.0, 50.0),
        Point::new(69.0, 50.0),
        1.0,
    );
    engine.commit();
    assert!(engine.boards["screen"].elements.is_empty());
}

#[test]
fn eraser_pressure_taper_does_not_hit_the_thin_end_of_a_stroke() {
    let tapered = Element {
        content: Content::Stroke {
            ink: None,
            tool: Tool::Pen,
            points: vec![
                Sample::new(Point::new(50.0, 0.0), Some(0.0)),
                Sample::new(Point::new(50.0, 100.0), Some(1.0)),
            ],
        },
        color: [255, 0, 0],
        width: Size::Largest.shape_width(),
        fade: Fade::Off,
        created: 0.0,
    };
    let mut engine = Engine::default();
    engine.add("screen", tapered);

    engine.begin("screen");
    engine.erase(
        "screen",
        Point::new(68.0, 10.0),
        Point::new(68.0, 10.0),
        Size::Smallest.shape_width() * 2.0,
    );
    engine.commit();
    assert_eq!(engine.boards["screen"].elements.len(), 1);

    engine.begin("screen");
    engine.erase(
        "screen",
        Point::new(60.0, 90.0),
        Point::new(60.0, 90.0),
        Size::Smallest.shape_width() * 2.0,
    );
    engine.commit();
    assert!(engine.boards["screen"].elements.is_empty());
}

#[test]
fn eraser_follows_smoothed_pen_outline_and_caps() {
    let straight = vec![(0.0, 0.0), (100.0, 0.0)];
    let corner = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)];
    for (name, points, from, to, radius, erased) in [
        (
            "interior",
            straight.clone(),
            (50.0, 1.0),
            (50.0, 1.0),
            0.0,
            true,
        ),
        (
            "end inside",
            straight.clone(),
            (50.0, 20.0),
            (50.0, 1.0),
            0.0,
            true,
        ),
        (
            "crossing",
            straight.clone(),
            (50.0, -20.0),
            (50.0, 20.0),
            0.0,
            true,
        ),
        (
            "edge tangent",
            straight.clone(),
            (50.0, 6.0),
            (50.0, 6.0),
            1.0,
            true,
        ),
        (
            "edge miss",
            straight.clone(),
            (50.0, 6.1),
            (50.0, 6.1),
            1.0,
            false,
        ),
        (
            "start cap",
            straight.clone(),
            (-4.9, 0.0),
            (-4.9, 0.0),
            0.0,
            true,
        ),
        ("end cap", straight, (104.9, 0.0), (104.9, 0.0), 0.0, true),
        (
            "corner interior",
            corner.clone(),
            (10.0, 2.0),
            (10.0, 2.0),
            0.0,
            true,
        ),
        (
            "corner miss",
            corner,
            (24.0, -4.0),
            (24.0, -4.0),
            0.1,
            false,
        ),
        (
            "singleton",
            vec![(10.0, 10.0)],
            (14.8, 10.0),
            (14.8, 10.0),
            0.0,
            true,
        ),
        (
            "singleton miss",
            vec![(10.0, 10.0)],
            (16.0, 10.0),
            (16.0, 10.0),
            0.0,
            false,
        ),
        (
            "repeated cap",
            vec![(10.0, 10.0); 3],
            (14.8, 10.0),
            (14.8, 10.0),
            0.0,
            true,
        ),
        (
            "degenerate miss",
            vec![(10.0, 10.0); 3],
            (100.0, 100.0),
            (100.0, 100.0),
            0.0,
            false,
        ),
        (
            "smoothed reversal interior",
            vec![(0.0, 0.0), (20.0, 0.0), (0.0, 0.0)],
            (14.0, 0.0),
            (14.0, 0.0),
            0.0,
            true,
        ),
        (
            "reversal miss",
            vec![(0.0, 0.0), (20.0, 0.0), (0.0, 0.0)],
            (20.0, 4.0),
            (20.0, 4.0),
            0.0,
            false,
        ),
    ] {
        let mut element = stroke(0.0);
        element.width = 10.0;
        element.content = Content::Stroke {
            ink: None,
            tool: Tool::Pen,
            points: points
                .into_iter()
                .map(|(x, y)| Sample::new(Point::new(x, y), None))
                .collect(),
        };
        let mut engine = Engine::default();
        engine.add("screen", element);
        engine.erase(
            "screen",
            Point::new(from.0, from.1),
            Point::new(to.0, to.1),
            radius,
        );
        assert_eq!(
            engine.boards["screen"].elements.is_empty(),
            erased,
            "{name}"
        );
    }
}

#[test]
fn shared_boards_keep_the_existing_saved_drawing_format() {
    let legacy = serde_json::json!({"elements": [stroke(10.0)]});
    let board: epic_pen_rs::engine::Board = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(serde_json::to_value(board).unwrap(), legacy);
}

#[test]
fn eraser_follows_smoothed_ink_instead_of_raw_pointer_corners() {
    for tool in [Tool::Pen, Tool::Highlighter] {
        for (at, erased) in [
            (Point::new(10.0, 2.0), true),
            (Point::new(18.0, 1.0), false),
        ] {
            let mut element = stroke(0.0);
            element.width = 10.0;
            element.content = Content::Stroke {
                ink: None,
                tool,
                points: [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)]
                    .map(|(x, y)| Sample::new(Point::new(x, y), None))
                    .to_vec(),
            };
            let mut engine = Engine::default();
            engine.add("screen", element);
            engine.erase("screen", at, at, 0.0);
            assert_eq!(
                engine.boards["screen"].elements.is_empty(),
                erased,
                "{tool:?} at {at:?}"
            );
        }
    }
}
