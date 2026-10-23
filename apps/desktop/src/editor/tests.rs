use super::*;
fn editor() -> Editor {
    let mut editor =
        Editor::new(InkStyle::from(&Settings::default()), BTreeMap::new());
    editor.edit(Edit::Tool(Tool::Pen), 0.0);
    editor
}
fn pointer(
    app: &mut Editor,
    id: u64,
    phase: Phase,
    point: Point,
    force: Option<f32>,
) {
    app.pointer(
        "test-display",
        PointerEvent {
            id,
            phase,
            point,
            force,
        },
        0.0,
    );
}
fn stroke(app: &mut Editor, id: u64, x: f32) {
    pointer(app, id, Phase::Start, Point::new(x, 10.0), Some(0.25));
    pointer(app, id, Phase::Move, Point::new(x, 60.0), Some(0.75));
    pointer(app, id, Phase::End, Point::new(x, 100.0), Some(0.5));
}
#[test]
fn pen_keeps_fine_motion_and_release_but_discards_duplicate_moves() {
    let mut app = editor();
    let origin = Point::new(50.0, 50.0);
    pointer(&mut app, 0, Phase::Start, origin, None);
    pointer(&mut app, 0, Phase::Move, origin, None);
    let fine = Point::new(50.05, 50.0);
    pointer(&mut app, 0, Phase::Move, fine, None);
    pointer(&mut app, 0, Phase::End, fine, None);
    let Content::Stroke {
        points,
        ink,
        ..
    } = &app.boards()["test-display"].elements[0].content
    else {
        panic!("expected pen ink");
    };
    assert_eq!(
        points.iter().map(|s| s.point).collect::<Vec<_>>(),
        [origin, fine, fine]
    );
    assert_eq!(*ink, Some(InkOptions::new(false, None)));
}
#[test]
fn pen_taps_leave_a_dot_and_pressure_mode_is_fixed_at_pointer_down() {
    let mut app = editor();
    app.edit(Edit::Pressure(true), 0.0);
    let at = Point::new(50.0, 50.0);
    pointer(&mut app, 0, Phase::Start, at, None);
    app.edit(Edit::Pressure(false), 0.0);
    pointer(&mut app, 0, Phase::End, at, None);
    let Content::Stroke {
        points,
        ink,
        ..
    } = &app.boards()["test-display"].elements[0].content
    else {
        panic!("expected pen ink");
    };
    assert_eq!(points.len(), 2);
    assert_ne!(points[0].point, points[1].point);
    assert!(points[0].point.distance(points[1].point) < 0.001);
    assert_eq!(*ink, Some(InkOptions::new(true, None)));
    assert!(
        crate::geometry::stroke_geometry(points, 5.0, false, *ink)
            .intersects_sweep(at, at, 0.0)
    );
}
#[test]
fn simultaneous_touch_strokes_keep_separate_points_and_pressure() {
    let mut app = editor();
    for id in [1, 2] {
        pointer(
            &mut app,
            id,
            Phase::Start,
            Point::new(id as f32 * 50.0, 10.0),
            Some(0.2),
        );
    }
    for id in [1, 2] {
        pointer(
            &mut app,
            id,
            Phase::End,
            Point::new(id as f32 * 50.0, 100.0),
            Some(0.8),
        );
    }
    let elements = &app.boards()["test-display"].elements;
    assert_eq!(elements.len(), 2);
    for element in elements {
        if let Content::Stroke {
            points,
            ..
        } = &element.content
        {
            assert_eq!(points.len(), 2);
            assert_eq!(points[0].pressure, 0.2);
            assert_eq!(points[1].pressure, 0.8);
            assert_eq!(points[0].point.x, points[1].point.x);
        } else {
            panic!("expected stroke");
        }
    }
}
#[test]
fn tool_switch_finishes_active_stroke_using_its_original_tool() {
    let mut app = editor();
    pointer(&mut app, 0, Phase::Start, Point::new(1.0, 1.0), None);
    app.edit(Edit::Tool(Tool::Highlighter), 0.0);
    assert!(!app.has_drafts());
    assert!(matches!(
        app.boards()["test-display"].elements[0].content,
        Content::Stroke {
            tool: Tool::Pen,
            ..
        }
    ));
}
#[test]
fn cancelled_touch_discards_its_stroke() {
    let mut app = editor();
    pointer(&mut app, 1, Phase::Start, Point::new(5.0, 5.0), None);
    pointer(&mut app, 1, Phase::Cancel, Point::new(5.0, 5.0), None);
    assert!(app.boards().is_empty());
}
#[test]
fn clicking_text_editor_does_not_start_a_replacement_text_mark() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Text), 0.0);
    pointer(&mut app, 0, Phase::Start, Point::new(10., 20.), None);
    app.update_text("Keep this text".into(), Point::new(50.0, 20.0));
    pointer(&mut app, 0, Phase::Start, Point::new(50., 40.), None);
    assert_eq!(app.text().unwrap().text, "Keep this text");
    assert_eq!(app.text().unwrap().at, Point::new(10., 20.));
}

#[test]
fn idle_repaints_follow_existing_ink_not_the_selected_fade_setting() {
    let mut app = editor();
    app.edit(Edit::Fade(Fade::Shortest), 0.0);
    assert_eq!(app.repaint_delay(0.0), None);
    stroke(&mut app, 1, 50.0);
    assert_eq!(app.repaint_delay(0.0), Some(Duration::from_secs(1)));
    assert_eq!(app.repaint_delay(1.2), Some(Duration::from_millis(16)));
    app.prune(3.0);
    assert_eq!(app.repaint_delay(3.0), None);
}
#[test]
fn switching_tools_starts_a_fading_stroke_when_input_is_committed() {
    let mut app = editor();
    app.edit(Edit::Fade(Fade::Shortest), 0.0);
    app.pointer(
        "test-display",
        PointerEvent {
            id: 1,
            phase: Phase::Start,
            point: Point::new(10.0, 10.0),
            force: None,
        },
        0.0,
    );
    app.pointer(
        "test-display",
        PointerEvent {
            id: 1,
            phase: Phase::Move,
            point: Point::new(100.0, 100.0),
            force: None,
        },
        0.0,
    );
    app.edit(Edit::Tool(Tool::Cursor), 10.0);
    let element = &app.boards()["test-display"].elements[0];
    assert_eq!(element.opacity(10.0), 1.0);
    assert!((element.opacity(element.created + 1.4) - 0.5).abs() < 1e-6);
}
#[test]
fn style_changes_preserve_active_stroke_and_do_not_create_an_undo_step() {
    let mut app = editor();
    pointer(&mut app, 1, Phase::Start, Point::new(10.0, 10.0), None);
    let original_color = app.style().color;
    let original_width = app.style().width(Tool::Pen);
    app.edit(Edit::Color([0, 0, 255]), 0.5);
    app.edit(Edit::Size(Size::Largest), 0.5);
    assert!(app.has_drafts());
    assert!(app.boards().is_empty());
    pointer(&mut app, 1, Phase::End, Point::new(20.0, 20.0), None);
    let element = &app.boards()["test-display"].elements[0];
    assert_eq!(element.color, original_color);
    assert_eq!(element.width, original_width);
    app.edit(Edit::Undo, 1.0);
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn eraser_cancel_restores_marks_and_commit_is_one_undo_action() {
    let mut app = editor();
    stroke(&mut app, 1, 50.0);
    stroke(&mut app, 2, 100.0);
    app.edit(Edit::Tool(Tool::Eraser), 0.0);
    pointer(&mut app, 0, Phase::Start, Point::new(50.0, 60.0), None);
    pointer(&mut app, 0, Phase::Move, Point::new(100.0, 60.0), None);
    assert!(app.boards()["test-display"].elements.is_empty());
    pointer(&mut app, 0, Phase::Cancel, Point::new(100.0, 60.0), None);
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
    pointer(&mut app, 0, Phase::Start, Point::new(50.0, 60.0), None);
    pointer(&mut app, 0, Phase::End, Point::new(100.0, 60.0), None);
    assert!(app.boards()["test-display"].elements.is_empty());
    app.edit(Edit::Undo, 0.0);
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
}
