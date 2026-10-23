use super::*;
fn editor() -> Editor {
    let mut editor = Editor::new(InkStyle::from(&Settings::default()), BTreeMap::new());
    editor.edit(Edit::Tool(Tool::Pen), 0.0);
    editor
}
fn pointer(app: &mut Editor, id: u64, phase: Phase, point: Point, force: Option<f32>) {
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
    let Content::Stroke { points, ink, .. } = &app.boards()["test-display"].elements[0].content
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
    let Content::Stroke { points, ink, .. } = &app.boards()["test-display"].elements[0].content
    else {
        panic!("expected pen ink");
    };
    assert_eq!(points.len(), 2);
    assert_ne!(points[0].point, points[1].point);
    assert!(points[0].point.distance(points[1].point) < 0.001);
    assert_eq!(*ink, Some(InkOptions::new(true, None)));
    assert!(
        crate::geometry::stroke_geometry(points, 5.0, false, *ink).intersects_sweep(at, at, 0.0)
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
        if let Content::Stroke { points, .. } = &element.content {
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

fn select(app: &mut Editor, at: Point) {
    app.edit(Edit::Tool(Tool::Select), 0.);
    pointer(app, 0, Phase::Start, at, None);
    pointer(app, 0, Phase::End, at, None);
}

#[test]
fn selecting_topmost_mark_and_moving_is_one_undoable_action() {
    let mut app = editor();
    stroke(&mut app, 1, 50.);
    stroke(&mut app, 2, 50.);
    let original = app.boards()["test-display"].clone();
    select(&mut app, Point::new(50., 50.));
    assert_eq!(app.selection.elements.len(), 1);
    assert!(Arc::ptr_eq(
        &app.selection.elements[0],
        &original.elements[1]
    ));
    pointer(&mut app, 0, Phase::Start, Point::new(50., 50.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(70., 60.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(90., 80.), None);
    pointer(&mut app, 0, Phase::End, Point::new(90., 80.), None);
    assert_eq!(
        app.boards()["test-display"].elements[0],
        original.elements[0]
    );
    let Content::Stroke { points, .. } = &app.boards()["test-display"].elements[1].content else {
        panic!()
    };
    assert_eq!(points[0].point, Point::new(90., 40.));
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], original);
    app.edit(Edit::Redo, 0.);
    assert_ne!(app.boards()["test-display"], original);
}

#[test]
fn box_selection_and_shift_toggle_only_affect_the_active_display() {
    let mut app = editor();
    stroke(&mut app, 1, 50.);
    stroke(&mut app, 2, 100.);
    app.edit(Edit::Tool(Tool::Select), 0.);
    // A reverse-direction marquee fully encloses both strokes.
    pointer(&mut app, 0, Phase::Start, Point::new(130., 130.), None);
    pointer(&mut app, 0, Phase::End, Point::new(20., 0.), None);
    assert_eq!(app.selection.elements.len(), 2);
    app.extend_selection(true);
    pointer(&mut app, 0, Phase::Start, Point::new(50., 50.), None);
    pointer(&mut app, 0, Phase::End, Point::new(50., 50.), None);
    assert_eq!(app.selection.elements.len(), 1);
    app.selection_display("other-display");
    app.edit(Edit::DeleteSelected, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
    assert!(app.selection_bounds("test-display").is_none());
}

#[test]
fn cancelled_transform_restores_geometry_and_selection_without_consuming_undo() {
    let mut app = editor();
    stroke(&mut app, 1, 50.);
    let original = app.boards()["test-display"].clone();
    select(&mut app, Point::new(50., 50.));
    pointer(&mut app, 0, Phase::Start, Point::new(50., 50.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(150., 50.), None);
    pointer(&mut app, 9, Phase::Cancel, Point::default(), None);
    assert_ne!(app.boards()["test-display"], original);
    pointer(&mut app, 0, Phase::Cancel, Point::default(), None);
    assert_eq!(app.boards()["test-display"], original);
    assert!(app.selection_bounds("test-display").is_some());
    app.edit(Edit::Undo, 0.);
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn resizing_uses_original_geometry_and_can_be_undone() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 100.), None);
    let original = app.boards()["test-display"].clone();
    select(&mut app, Point::new(20., 50.));
    let bounds = app.selection_bounds("test-display").unwrap();
    let target = Point::new(bounds.max.x + 100., bounds.max.y + 100.);
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(
        &mut app,
        0,
        Phase::Move,
        Point::new(target.x - 10., target.y - 10.),
        None,
    );
    pointer(&mut app, 0, Phase::End, target, None);
    let Content::Stroke { points, .. } = &app.boards()["test-display"].elements[0].content else {
        panic!()
    };
    assert!(points[1].point.x > 190. && points[1].point.x < 201.);
    assert_eq!(points[1].point.x, points[1].point.y);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], original);
}

#[test]
fn duplicate_nudge_and_delete_are_independent_reversible_edits() {
    let mut app = editor();
    stroke(&mut app, 1, 50.);
    select(&mut app, Point::new(50., 50.));
    let original = app.boards()["test-display"].clone();
    app.edit(Edit::DuplicateSelected, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
    assert_eq!(app.selection.elements.len(), 1);
    assert_eq!(
        app.boards()["test-display"].elements[0],
        original.elements[0]
    );
    let duplicated = app.boards()["test-display"].clone();
    app.edit(Edit::Nudge(Point::new(10., -1.)), 0.);
    let nudged = app.boards()["test-display"].clone();
    assert_ne!(duplicated, nudged);
    app.edit(Edit::DeleteSelected, 0.);
    assert_eq!(app.boards()["test-display"], original);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], nudged);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], duplicated);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], original);
}

#[test]
fn expired_selection_cannot_delete_a_different_element() {
    let mut app = editor();
    app.edit(Edit::Fade(Fade::Shortest), 0.);
    stroke(&mut app, 1, 50.);
    app.edit(Edit::Fade(Fade::Off), 0.);
    stroke(&mut app, 2, 100.);
    select(&mut app, Point::new(50., 50.));
    app.prune(10.);
    assert!(app.selection_bounds("test-display").is_none());
    app.edit(Edit::DeleteSelected, 10.);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
}

#[test]
fn select_all_before_pointer_input_and_text_resize_preserve_content() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Text), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    app.update_text("Hello\nworld".into(), Point::new(100., 40.));
    app.edit(Edit::Tool(Tool::Select), 0.);
    app.selection_display("test-display");
    app.edit(Edit::SelectAll, 0.);
    let bounds = app.selection_bounds("test-display").unwrap();
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(&mut app, 0, Phase::End, Point::new(220., 100.), None);
    let Content::Text {
        text,
        bounds,
        font_size,
        ..
    } = &app.boards()["test-display"].elements[0].content
    else {
        panic!()
    };
    assert_eq!(text, "Hello\nworld");
    assert_eq!(*bounds, Point::new(200., 80.));
    assert_eq!(*font_size, Size::Medium.font_size() * 2.);
}

#[test]
fn hand_pan_and_zoom_keep_document_coordinates_and_undo_history() {
    let mut app = editor();
    stroke(&mut app, 1, 50.);
    let original = app.boards()["test-display"].clone();
    app.edit(Edit::Tool(Tool::Hand), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(10., 20.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(110., 70.), None);
    assert_eq!(app.viewport("test-display").offset, Point::new(100., 50.));
    pointer(&mut app, 0, Phase::Cancel, Point::default(), None);
    assert_eq!(app.viewport("test-display"), Viewport::default());
    app.pan("test-display", Point::new(100., 50.));
    let anchor = Point::new(300., 200.);
    let before = app.viewport("test-display").scene(anchor);
    app.zoom("test-display", anchor, 2.);
    assert_eq!(app.viewport("test-display").scene(anchor), before);
    assert_eq!(app.boards()["test-display"], original);
    app.edit(Edit::Undo, 0.);
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn laser_is_transient_and_never_enters_history_or_saved_boards() {
    let mut app = editor();
    stroke(&mut app, 1, 50.);
    let original = app.persisted_boards();
    app.edit(Edit::Tool(Tool::Laser), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(10., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 20.), None);
    assert!(!app.laser_outlines("test-display", 0.).is_empty());
    assert_eq!(app.persisted_boards(), original);
    assert_eq!(app.repaint_delay(0.), Some(Duration::from_millis(16)));
    app.prune(2.);
    assert!(app.laser_outlines("test-display", 2.).is_empty());
    app.edit(Edit::Undo, 2.);
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn click_click_linear_path_keeps_vertices_until_enter_and_drag_commits_directly() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Line), 0.);
    for at in [
        Point::new(10., 10.),
        Point::new(80., 10.),
        Point::new(80., 80.),
    ] {
        pointer(&mut app, 0, Phase::Start, at, None);
        pointer(&mut app, 0, Phase::End, at, None);
    }
    assert!(app.boards().is_empty());
    assert!(app.has_drafts());
    app.edit(Edit::FinishPath, 0.);
    let Content::Stroke { points, .. } = &app.boards()["test-display"].elements[0].content else {
        panic!()
    };
    assert_eq!(
        points.iter().map(|p| p.point).collect::<Vec<_>>(),
        [
            Point::new(10., 10.),
            Point::new(80., 10.),
            Point::new(80., 80.)
        ]
    );
    app.edit(Edit::Tool(Tool::Line), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(200., 10.), None);
    pointer(&mut app, 0, Phase::End, Point::new(250., 10.), None);
    assert!(!app.has_drafts());
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
}

#[test]
fn rotated_selection_stays_pickable_and_rotation_is_one_undo_step() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 60.), None);
    select(&mut app, Point::new(40., 40.));
    let before = app.boards()["test-display"].clone();
    let bounds = app.selection_bounds("test-display").unwrap();
    let center = Point::new(
        (bounds.min.x + bounds.max.x) / 2.,
        (bounds.min.y + bounds.max.y) / 2.,
    );
    let handle = bounds.rotation_handle(1.);
    pointer(&mut app, 0, Phase::Start, handle, None);
    pointer(
        &mut app,
        0,
        Phase::End,
        handle.rotate(center, std::f32::consts::FRAC_PI_2),
        None,
    );
    assert!(
        (app.boards()["test-display"].elements[0].appearance.angle - std::f32::consts::FRAC_PI_2)
            .abs()
            < 0.0001
    );
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], before);
}

#[test]
fn frame_captures_children_moves_them_and_undo_restores_membership() {
    let mut app = editor();
    stroke(&mut app, 1, 50.);
    app.edit(Edit::Tool(Tool::Frame), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(10., 0.), None);
    pointer(&mut app, 0, Phase::End, Point::new(150., 120.), None);
    let board = &app.boards()["test-display"];
    assert_eq!(
        board.elements[0].appearance.frame,
        Some(board.elements[1].appearance.id)
    );
    assert!(app.frame_clip("test-display", &board.elements[0]).is_some());
    select(&mut app, Point::new(100., 0.));
    app.edit(Edit::Nudge(Point::new(10., 20.)), 0.);
    let Content::Stroke { points, .. } = &app.boards()["test-display"].elements[0].content else {
        panic!()
    };
    assert_eq!(points[0].point, Point::new(60., 30.));
    app.edit(Edit::Undo, 0.);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
    assert_eq!(
        app.boards()["test-display"].elements[0].appearance.frame,
        None
    );
}

#[test]
fn moving_a_bound_shape_updates_the_arrow_in_the_same_undo_step() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 100.), None);
    app.edit(Edit::Tool(Tool::Arrow), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(100., 60.), None);
    pointer(&mut app, 0, Phase::End, Point::new(220., 60.), None);
    assert!(
        app.boards()["test-display"].elements[1]
            .appearance
            .start_binding
            .is_some()
    );
    select(&mut app, Point::new(40., 40.));
    let before = app.boards()["test-display"].clone();
    app.edit(Edit::Nudge(Point::new(20., 0.)), 0.);
    let Content::Stroke { points, .. } = &app.boards()["test-display"].elements[1].content else {
        panic!()
    };
    assert_eq!(points[0].point, Point::new(120., 60.));
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], before);
}

#[test]
fn image_is_only_inserted_when_placed_and_survives_serialization() {
    let mut app = editor();
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    app.prepare_image(png.into_inner(), Point::new(20., 20.));
    app.edit(Edit::Tool(Tool::Image), 0.);
    assert!(app.boards().is_empty());
    pointer(&mut app, 0, Phase::Start, Point::new(100., 100.), None);
    assert_eq!(app.tool(), Tool::Select);
    let saved = serde_json::to_string(&app.persisted_boards()).unwrap();
    let loaded = serde_json::from_str::<BTreeMap<String, Board>>(&saved).unwrap();
    assert_eq!(&loaded, app.boards());
    app.edit(Edit::Undo, 0.);
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn sticky_note_can_be_reedited_cancelled_and_undone() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::StickyNote), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    assert!(app.text().unwrap().note);
    assert_eq!(app.text().unwrap().bounds, Point::new(250., 250.));
    app.update_text("First note".into(), Point::new(250., 250.));
    app.finish(true, 0.);
    assert!(app.boards()["test-display"].elements[0].appearance.note);
    let original = app.boards()["test-display"].clone();
    assert!(app.edit_text_at("test-display", Point::new(30., 30.)));
    assert_eq!(app.text().unwrap().text, "First note");
    app.update_text("Cancelled".into(), Point::new(250., 250.));
    app.finish(false, 0.);
    assert_eq!(app.boards()["test-display"], original);
    assert!(app.edit_text_at("test-display", Point::new(30., 30.)));
    app.update_text("Second note".into(), Point::new(250., 250.));
    app.finish(true, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], original);
}

#[test]
fn bucket_fill_commits_on_release_and_cancel_or_second_touch_does_not_paint() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(120., 120.), None);
    app.edit(Edit::Tool(Tool::BucketFill), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(50., 50.), None);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
    pointer(&mut app, 0, Phase::Cancel, Point::new(50., 50.), None);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
    pointer(&mut app, 0, Phase::Start, Point::new(50., 50.), None);
    pointer(&mut app, 1, Phase::Start, Point::new(50., 50.), None);
    pointer(&mut app, 0, Phase::End, Point::new(50., 50.), None);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
    pointer(&mut app, 0, Phase::Start, Point::new(50., 50.), None);
    pointer(&mut app, 0, Phase::End, Point::new(50., 50.), None);
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
    assert!(
        app.boards()["test-display"].elements[1]
            .appearance
            .fill_only
    );
    assert_eq!(app.tool(), Tool::BucketFill);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
}

#[test]
fn automatic_shape_and_tool_lock_commit_native_elements() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::AutoShape), 0.);
    for (phase, p) in [
        (Phase::Start, Point::new(20., 20.)),
        (Phase::Move, Point::new(140., 20.)),
        (Phase::Move, Point::new(140., 100.)),
        (Phase::Move, Point::new(20., 100.)),
        (Phase::End, Point::new(20., 20.)),
    ] {
        pointer(&mut app, 0, phase, p, None);
    }
    assert!(matches!(
        app.boards()["test-display"].elements[0].content,
        Content::Stroke {
            tool: Tool::Rectangle,
            ..
        }
    ));
    app.edit(Edit::LockTool(true), 0.);
    app.edit(Edit::Tool(Tool::Diamond), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(200., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(300., 100.), None);
    assert_eq!(app.tool(), Tool::Diamond);
    app.edit(Edit::LockTool(false), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(400., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(500., 100.), None);
    assert_eq!(app.tool(), Tool::Select);
}

#[test]
fn editing_a_line_vertex_leaves_other_vertices_fixed_and_undo_restores_it() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Line), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(120., 20.), None);
    let original = app.boards()["test-display"].clone();
    pointer(&mut app, 0, Phase::Start, Point::new(120., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(120., 80.), None);
    let Content::Stroke { points, .. } = &app.boards()["test-display"].elements[0].content else {
        panic!()
    };
    assert_eq!(points[0].point, Point::new(20., 20.));
    assert_eq!(points[1].point, Point::new(120., 80.));
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], original);
}

#[test]
fn snapshots_preserve_committed_geometry_during_a_transform() {
    let mut app = editor();
    stroke(&mut app, 0, 50.);
    let committed = app.persisted_boards();
    select(&mut app, Point::new(50., 50.));
    pointer(&mut app, 0, Phase::Start, Point::new(50., 50.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(100., 50.), None);
    assert_ne!(&committed, app.boards());
    assert_eq!(app.persisted_boards(), committed);
    pointer(&mut app, 0, Phase::End, Point::new(100., 50.), None);
    assert_ne!(app.persisted_boards(), committed);
}

#[test]
fn hidden_frame_content_is_not_pickable_or_erasable() {
    let mut app = editor();
    stroke(&mut app, 0, 50.);
    app.edit(Edit::Tool(Tool::Frame), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 0.), None);
    pointer(&mut app, 0, Phase::End, Point::new(120., 120.), None);
    let frame_id = app.boards()["test-display"].elements[1].appearance.id;
    // A stroke can extend beyond its frame after editing its vertices.
    let child = &mut app.engine.boards.get_mut("test-display").unwrap().elements[0];
    let child = Arc::make_mut(child);
    child.appearance.frame = Some(frame_id);
    if let Content::Stroke { points, .. } = &mut child.content {
        points[0].point = Point::new(50., -100.);
    }
    assert!(
        app.engine
            .pick("test-display", Point::new(50., -50.), 0.)
            .is_none()
    );
    app.engine.begin("test-display");
    app.engine.erase(
        "test-display",
        Point::new(50., -50.),
        Point::new(50., -40.),
        2.,
    );
    app.engine.commit();
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
    assert!(
        app.engine
            .pick("test-display", Point::new(50., 50.), 0.)
            .is_some()
    );
}

#[test]
fn arrow_end_styles_survive_save_and_edit_as_independent_undo_steps() {
    use crate::model::{Arrowhead, StrokeStyle};
    let mut app = editor();
    app.edit(Edit::StartHead(Some(Arrowhead::CardinalityOneOrMany)), 0.);
    app.edit(Edit::EndHead(Some(Arrowhead::TriangleOutline)), 0.);
    app.edit(Edit::Rounded(true), 0.);
    app.edit(Edit::StrokeStyle(StrokeStyle::Dotted), 0.);
    app.edit(Edit::Tool(Tool::Arrow), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(40., 40.), None);
    pointer(&mut app, 0, Phase::End, Point::new(180., 100.), None);
    let before = app.boards()["test-display"].clone();
    let appearance = &before.elements[0].appearance;
    assert_eq!(appearance.start_head, Some(Arrowhead::CardinalityOneOrMany));
    assert_eq!(appearance.end_head, Some(Arrowhead::TriangleOutline));
    assert!(appearance.rounded);
    assert_eq!(appearance.stroke_style, StrokeStyle::Dotted);
    app.edit(Edit::StrokeStyle(StrokeStyle::Dashed), 0.);
    assert_eq!(
        app.boards()["test-display"].elements[0]
            .appearance
            .stroke_style,
        StrokeStyle::Dashed
    );
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], before);
    app.selection_display("test-display");
    app.edit(Edit::SelectAll, 0.);
    app.edit(Edit::EndHead(None), 0.);
    let end_removed = app.boards()["test-display"].clone();
    assert_eq!(end_removed.elements[0].appearance.end_head, None);
    app.edit(Edit::StartHead(None), 0.);
    assert!(
        crate::geometry::arrowhead_shapes(&app.boards()["test-display"].elements[0])
            .unwrap()
            .1
            .is_empty()
    );
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], end_removed);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], before);
    let json = serde_json::to_string(&app.persisted_boards()).unwrap();
    let restored = Editor::new(
        InkStyle::from(&Settings::default()),
        serde_json::from_str(&json).unwrap(),
    );
    assert_eq!(restored.boards()["test-display"], before);
}

#[test]
fn arrowhead_changes_leave_non_arrow_geometry_unchanged() {
    use crate::model::Arrowhead;
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 80.), None);
    let before = app.boards()["test-display"].clone();
    app.edit(Edit::StartHead(Some(Arrowhead::CircleOutline)), 0.);
    app.edit(Edit::EndHead(None), 0.);
    assert_eq!(app.boards()["test-display"], before);
    // A no-op style choice must not consume an undo step.
    app.edit(Edit::Undo, 0.);
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn arrowhead_defaults_and_legacy_names_remain_readable() {
    use crate::model::{Appearance, Arrowhead, ShapeStyle};
    let appearance: Appearance = serde_json::from_str("{\"id\":1}").unwrap();
    assert_eq!(appearance.start_head, None);
    assert!(!appearance.image_flip_x && !appearance.image_flip_y);
    assert_eq!(appearance.end_head, Some(Arrowhead::Arrow));
    assert!(!appearance.rounded);
    let shape: ShapeStyle = serde_json::from_str("{}").unwrap();
    assert_eq!(shape.end_head, Some(Arrowhead::Arrow));
    for (legacy, expected) in [
        ("dot", Arrowhead::Circle),
        ("crowfoot_one", Arrowhead::CardinalityOne),
        ("crowfoot_many", Arrowhead::CardinalityMany),
        ("crowfoot_one_or_many", Arrowhead::CardinalityOneOrMany),
    ] {
        assert_eq!(
            serde_json::from_value::<Arrowhead>(serde_json::json!(legacy)).unwrap(),
            expected
        );
    }
}

#[test]
fn lasso_selects_diamond_outline_and_rejects_a_notch_through_rectangle() {
    fn lasso(app: &mut Editor, path: &[[f32; 2]]) {
        app.edit(Edit::Tool(Tool::Lasso), 0.);
        pointer(
            app,
            0,
            Phase::Start,
            Point::new(path[0][0], path[0][1]),
            None,
        );
        for p in &path[1..] {
            pointer(app, 0, Phase::Move, Point::new(p[0], p[1]), None);
        }
        pointer(app, 0, Phase::End, Point::new(path[0][0], path[0][1]), None);
    }
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Diamond), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(80., 80.), None);
    let before = app.boards()["test-display"].clone();
    lasso(&mut app, &[[51., 5.], [95., 51.], [51., 95.], [5., 51.]]);
    assert_eq!(app.selection.elements.len(), 1);
    assert_eq!(app.boards()["test-display"], before);
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(80., 80.), None);
    lasso(
        &mut app,
        &[
            [0., 0.],
            [40., 0.],
            [50., 60.],
            [60., 0.],
            [100., 0.],
            [100., 100.],
            [0., 100.],
        ],
    );
    assert!(app.selection.elements.is_empty());
}

#[test]
fn lasso_selecting_a_frame_does_not_separately_select_its_children() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(30., 30.), None);
    pointer(&mut app, 0, Phase::End, Point::new(70., 70.), None);
    app.edit(Edit::Tool(Tool::Frame), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(10., 10.), None);
    pointer(&mut app, 0, Phase::End, Point::new(90., 90.), None);
    assert!(
        app.boards()["test-display"].elements[0]
            .appearance
            .frame
            .is_some()
    );
    app.edit(Edit::Tool(Tool::Lasso), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(-10., -10.), None);
    for p in [
        Point::new(110., -10.),
        Point::new(110., 110.),
        Point::new(-10., 110.),
    ] {
        pointer(&mut app, 0, Phase::Move, p, None);
    }
    pointer(&mut app, 0, Phase::End, Point::new(-10., -10.), None);
    assert_eq!(app.selection.elements.len(), 1);
    assert!(matches!(
        app.selection.elements[0].content,
        Content::Stroke {
            tool: Tool::Frame,
            ..
        }
    ));
}

#[test]
fn corner_resize_can_cross_anchor_on_either_axis_and_undo_as_one_edit() {
    for tool in [Tool::Rectangle, Tool::Diamond, Tool::Ellipse, Tool::Pen] {
        for (sx, sy) in [(-1., 1.), (1., -1.), (-1., -1.), (-2., 0.5)] {
            let mut app = editor();
            app.edit(Edit::Tool(tool), 0.);
            pointer(&mut app, 0, Phase::Start, Point::new(40., 40.), None);
            pointer(&mut app, 0, Phase::End, Point::new(120., 100.), None);
            select(&mut app, Point::new(80., 40.));
            // The pen's diagonal is picked at its midpoint.
            if app.selection.elements.is_empty() {
                select(&mut app, Point::new(80., 70.));
            }
            assert_eq!(app.selection.elements.len(), 1, "{tool:?}");
            let before = app.boards()["test-display"].clone();
            let bounds = app.selection_bounds("test-display").unwrap();
            let anchor = bounds.min;
            let target = Point::new(
                anchor.x + (bounds.max.x - anchor.x) * sx,
                anchor.y + (bounds.max.y - anchor.y) * sy,
            );
            pointer(&mut app, 0, Phase::Start, bounds.max, None);
            pointer(
                &mut app,
                0,
                Phase::Move,
                Point::new(anchor.x, anchor.y),
                None,
            );
            pointer(&mut app, 0, Phase::End, target, None);
            let Content::Stroke { points: old, .. } = &before.elements[0].content else {
                panic!()
            };
            let Content::Stroke { points: new, .. } =
                &app.boards()["test-display"].elements[0].content
            else {
                panic!()
            };
            for (old, new) in old.iter().zip(new) {
                assert!(
                    (new.point.x - (anchor.x + (old.point.x - anchor.x) * sx)).abs() < 0.001,
                    "{tool:?} x"
                );
                assert!(
                    (new.point.y - (anchor.y + (old.point.y - anchor.y) * sy)).abs() < 0.001,
                    "{tool:?} y"
                );
            }
            app.edit(Edit::Undo, 0.);
            assert_eq!(app.boards()["test-display"], before);
        }
    }
}

#[test]
fn constrained_resize_uses_the_larger_axis_ratio_and_preserves_flip_direction() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(40., 40.), None);
    pointer(&mut app, 0, Phase::End, Point::new(120., 100.), None);
    select(&mut app, Point::new(80., 40.));
    let bounds = app.selection_bounds("test-display").unwrap();
    let before = app.boards()["test-display"].clone();
    app.constrain = true;
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(
        &mut app,
        0,
        Phase::End,
        Point::new(
            bounds.min.x - 2. * (bounds.max.x - bounds.min.x),
            bounds.min.y + 0.5 * (bounds.max.y - bounds.min.y),
        ),
        None,
    );
    let Content::Stroke { points: old, .. } = &before.elements[0].content else {
        panic!()
    };
    let Content::Stroke { points: new, .. } = &app.boards()["test-display"].elements[0].content
    else {
        panic!()
    };
    for (old, new) in old.iter().zip(new) {
        assert!((new.point.x - (bounds.min.x - 2. * (old.point.x - bounds.min.x))).abs() < 0.001);
        assert!((new.point.y - (bounds.min.y + 2. * (old.point.y - bounds.min.y))).abs() < 0.001);
    }
    let json = serde_json::to_string(&app.persisted_boards()).unwrap();
    let restored = Editor::new(
        InkStyle::from(&Settings::default()),
        serde_json::from_str(&json).unwrap(),
    );
    assert_eq!(app.boards(), restored.boards());
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], before);
}

#[test]
fn image_corner_flips_keep_normalized_bounds_and_restore_with_undo_and_save() {
    for (flip_x, flip_y) in [(true, false), (false, true), (true, true)] {
        let mut app = editor();
        let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        app.prepare_image(png.into_inner(), Point::new(80., 60.));
        app.edit(Edit::Tool(Tool::Image), 0.);
        pointer(&mut app, 0, Phase::Start, Point::new(100., 100.), None);
        let before = app.boards()["test-display"].clone();
        let bounds = app.selection_bounds("test-display").unwrap();
        let target = Point::new(
            if flip_x {
                2. * bounds.min.x - bounds.max.x
            } else {
                bounds.max.x
            },
            if flip_y {
                2. * bounds.min.y - bounds.max.y
            } else {
                bounds.max.y
            },
        );
        pointer(&mut app, 0, Phase::Start, bounds.max, None);
        pointer(&mut app, 0, Phase::Move, target, None);
        pointer(&mut app, 0, Phase::End, target, None);
        let element = &app.boards()["test-display"].elements[0];
        assert_eq!(element.appearance.image_flip_x, flip_x);
        assert_eq!(element.appearance.image_flip_y, flip_y);
        let Content::Image {
            at, bounds: size, ..
        } = &element.content
        else {
            panic!()
        };
        assert_eq!(*size, Point::new(80., 60.));
        assert_eq!(
            *at,
            Point::new(
                if flip_x { 20. } else { 100. },
                if flip_y { 40. } else { 100. }
            )
        );
        let json = serde_json::to_string(&app.persisted_boards()).unwrap();
        let restored = Editor::new(
            InkStyle::from(&Settings::default()),
            serde_json::from_str(&json).unwrap(),
        );
        assert_eq!(app.boards(), restored.boards());
        app.edit(Edit::Undo, 0.);
        assert_eq!(app.boards()["test-display"], before);
    }
}

#[test]
fn resizing_frame_reconciles_members_without_moving_children_and_is_undoable() {
    let mut app = editor();
    for (a, b) in [
        (Point::new(20., 20.), Point::new(40., 40.)),
        (Point::new(70., 20.), Point::new(90., 40.)),
        (Point::new(120., 20.), Point::new(140., 40.)),
    ] {
        app.edit(Edit::Tool(Tool::Rectangle), 0.);
        pointer(&mut app, 0, Phase::Start, a, None);
        pointer(&mut app, 0, Phase::End, b, None);
    }
    app.edit(Edit::Tool(Tool::Frame), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(0., 0.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 100.), None);
    let before = app.boards()["test-display"].clone();
    let frame_id = before.elements[3].appearance.id;
    let bounds = app.selection_bounds("test-display").unwrap();
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(&mut app, 0, Phase::End, Point::new(80., 100.), None);
    let board = &app.boards()["test-display"];
    assert_eq!(board.elements[0].appearance.frame, Some(frame_id));
    assert_eq!(board.elements[1].appearance.frame, Some(frame_id)); // border crossing stays
    assert_eq!(board.elements[2].appearance.frame, None);
    for i in 0..3 {
        assert_eq!(board.elements[i].content, before.elements[i].content);
    }
    let crossing = board.clone();
    let bounds = app.selection_bounds("test-display").unwrap();
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(&mut app, 0, Phase::End, Point::new(50., 100.), None);
    assert_eq!(
        app.boards()["test-display"].elements[1].appearance.frame,
        None
    );
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], crossing);
    app.selection_display("test-display");
    // Pick the frame's empty bottom edge after undo clears the selection.
    select(&mut app, Point::new(50., 100.));
    let bounds = app.selection_bounds("test-display").unwrap();
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(&mut app, 0, Phase::End, Point::new(160., 100.), None);
    let grown = app.boards()["test-display"].clone();
    assert_eq!(
        grown.elements[2].appearance.frame,
        Some(frame_id),
        "{grown:?}"
    );
    for i in 0..3 {
        assert_eq!(grown.elements[i].content, before.elements[i].content);
    }
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], crossing);
    select(&mut app, Point::new(50., 100.));
    assert_eq!(app.selection.elements.len(), 1);
    let bounds = app.selection_bounds("test-display").unwrap();
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(&mut app, 0, Phase::Move, Point::new(200., 150.), None);
    pointer(&mut app, 0, Phase::Cancel, Point::new(200., 150.), None);
    assert_eq!(app.boards()["test-display"], crossing);
}

#[test]
fn new_or_resized_frames_do_not_steal_other_frame_children() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(30., 30.), None);
    pointer(&mut app, 0, Phase::End, Point::new(40., 40.), None);
    app.edit(Edit::Tool(Tool::Frame), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(0., 0.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 100.), None);
    let owner = app.boards()["test-display"].elements[1].appearance.id;
    app.edit(Edit::Tool(Tool::Frame), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(80., 80.), None);
    assert_eq!(
        app.boards()["test-display"].elements[0].appearance.frame,
        Some(owner)
    );
    let bounds = app.selection_bounds("test-display").unwrap();
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(&mut app, 0, Phase::End, Point::new(150., 150.), None);
    assert_eq!(
        app.boards()["test-display"].elements[0].appearance.frame,
        Some(owner)
    );
}

#[test]
fn automatic_shape_preview_uses_raw_sketch_and_never_enters_saved_history() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::AutoShape), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(140., 20.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(140., 100.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(20., 100.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(20., 20.), None);
    let draft = app.drafts().next().unwrap();
    assert!(matches!(
        draft.element.content,
        Content::Stroke {
            tool: Tool::AutoShape,
            ..
        }
    ));
    let preview = draft.preview.clone().unwrap();
    assert!(matches!(
        preview.content,
        Content::Stroke {
            tool: Tool::Rectangle,
            ..
        }
    ));
    assert_eq!(preview.appearance.seed, 1);
    assert_eq!(preview.appearance.opacity, 0.7);
    assert!(app.persisted_boards().is_empty());
    pointer(&mut app, 0, Phase::Move, Point::new(20., 20.), None);
    assert!(Arc::ptr_eq(
        app.drafts().next().unwrap().preview.as_ref().unwrap(),
        &preview
    ));
    pointer(&mut app, 0, Phase::End, Point::new(20., 20.), None);
    assert!(app.drafts().next().is_none());
    let committed = &app.boards()["test-display"].elements[0];
    assert_eq!(committed.content, preview.content);
    assert_eq!(committed.appearance.opacity, 1.);
    assert_ne!(committed.appearance.seed, 1);
    assert_eq!(app.tool(), Tool::AutoShape);
    app.edit(Edit::Undo, 0.);
    assert!(app.boards()["test-display"].elements.is_empty());
    pointer(&mut app, 1, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 1, Phase::Move, Point::new(80., 20.), None);
    pointer(&mut app, 1, Phase::Move, Point::new(140., 20.), None);
    assert!(app.drafts().next().unwrap().preview.is_none()); // lines do not preview
    pointer(&mut app, 1, Phase::Cancel, Point::new(140., 20.), None);
    assert!(app.drafts().next().is_none());
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn automatic_lines_upgrade_only_when_endpoints_have_distinct_binding_targets() {
    use crate::model::Arrowhead;
    for (a, b, expected, start_bound, end_bound) in [
        (
            Point::new(100., 60.),
            Point::new(180., 60.),
            Tool::Arrow,
            true,
            false,
        ),
        (
            Point::new(180., 60.),
            Point::new(220., 60.),
            Tool::Arrow,
            false,
            true,
        ),
        (
            Point::new(100., 60.),
            Point::new(220., 60.),
            Tool::Arrow,
            true,
            true,
        ),
        (
            Point::new(40., 60.),
            Point::new(80., 60.),
            Tool::Line,
            false,
            false,
        ),
        (
            Point::new(360., 60.),
            Point::new(440., 60.),
            Tool::Line,
            false,
            false,
        ),
    ] {
        let mut app = editor();
        for x in [20., 220.] {
            app.edit(Edit::Tool(Tool::Rectangle), 0.);
            pointer(&mut app, 0, Phase::Start, Point::new(x, 20.), None);
            pointer(&mut app, 0, Phase::End, Point::new(x + 80., 100.), None);
        }
        let before = app.boards()["test-display"].clone();
        app.edit(Edit::EndHead(Some(Arrowhead::DiamondOutline)), 0.);
        app.edit(Edit::StartHead(Some(Arrowhead::Circle)), 0.);
        app.edit(Edit::Tool(Tool::AutoShape), 0.);
        pointer(&mut app, 0, Phase::Start, a, None);
        pointer(
            &mut app,
            0,
            Phase::Move,
            Point::new((a.x + b.x) / 2., a.y),
            None,
        );
        pointer(&mut app, 0, Phase::Move, b, None);
        assert!(app.drafts().next().unwrap().preview.is_none());
        pointer(&mut app, 0, Phase::End, b, None);
        let element = &app.boards()["test-display"].elements[2];
        assert!(
            matches!(&element.content,Content::Stroke{tool,..} if *tool==expected),
            "{a:?} -> {b:?}"
        );
        assert_eq!(element.appearance.start_binding.is_some(), start_bound);
        assert_eq!(element.appearance.end_binding.is_some(), end_bound);
        if expected == Tool::Arrow {
            assert_eq!(element.appearance.start_head, None);
            assert_eq!(element.appearance.end_head, Some(Arrowhead::DiamondOutline));
        }
        app.edit(Edit::Undo, 0.);
        assert_eq!(app.boards()["test-display"], before);
    }
}

#[test]
fn tool_switch_finalizes_an_automatic_connector_exactly_once() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::End, Point::new(100., 100.), None);
    app.edit(Edit::Tool(Tool::AutoShape), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(100., 60.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(160., 60.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(220., 60.), None);
    app.edit(Edit::Tool(Tool::Pen), 0.);
    let board = &app.boards()["test-display"];
    assert_eq!(board.elements.len(), 2);
    assert!(matches!(
        board.elements[1].content,
        Content::Stroke {
            tool: Tool::Arrow,
            ..
        }
    ));
    assert!(board.elements[1].appearance.start_binding.is_some());
    pointer(&mut app, 0, Phase::End, Point::new(220., 60.), None);
    assert_eq!(app.boards()["test-display"].elements.len(), 2);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
}

#[test]
fn canvas_text_paste_matches_line_spacing_normalization_and_single_undo() {
    let measure = |text: &str| {
        Point::new(
            text.split('\n')
                .map(|line| line.chars().count())
                .max()
                .unwrap_or(0) as f32
                * 10.,
            text.split('\n').count() as f32 * 24.,
        )
    };
    let mut app = editor();
    app.style.shape.text_font = crate::model::TextFont::Native;
    app.paste_text(
        "test-display",
        TextPaste {
            at: Point::new(100., 100.),
            text: "\tAlpha\r\n\n\n Beta \n".into(),
            plain: false,
            max_width: 800.,
        },
        measure,
        0.,
    );
    let board = app.boards()["test-display"].clone();
    assert_eq!(board.elements.len(), 2);
    assert_eq!(app.selection.elements.len(), 2);
    for (element, text, at) in [
        (&board.elements[0], "Alpha", Point::new(75., 88.)),
        (&board.elements[1], "Beta", Point::new(80., 156.)),
    ] {
        let Content::Text {
            at: actual,
            text: actual_text,
            ..
        } = &element.content
        else {
            panic!()
        };
        assert_eq!(*actual, at);
        assert_eq!(actual_text, text);
    }
    assert_eq!(app.tool(), Tool::Select);
    let saved = serde_json::to_string(&app.persisted_boards()).unwrap();
    let restored = Editor::new(
        InkStyle::from(&Settings::default()),
        serde_json::from_str(&saved).unwrap(),
    );
    assert_eq!(app.boards(), restored.boards());
    app.edit(Edit::Undo, 0.);
    assert!(app.boards()["test-display"].elements.is_empty());
    app.edit(Edit::Redo, 0.);
    assert_eq!(app.boards()["test-display"], board);
}

#[test]
fn plain_paste_keeps_multiline_text_together_and_wraps_to_view_width() {
    let measure = |text: &str| {
        Point::new(
            text.split('\n')
                .map(|line| line.chars().count())
                .max()
                .unwrap_or(0) as f32
                * 10.,
            text.split('\n').count() as f32 * 24.,
        )
    };
    let mut app = editor();
    app.style.shape.text_font = crate::model::TextFont::Native;
    app.paste_text(
        "test-display",
        TextPaste {
            at: Point::new(100., 100.),
            text: "Alpha\nBeta".into(),
            plain: true,
            max_width: 800.,
        },
        measure,
        0.,
    );
    let board = &app.boards()["test-display"];
    assert_eq!(board.elements.len(), 1);
    assert!(
        matches!(&board.elements[0].content,Content::Text{text,bounds,..} if text=="Alpha\nBeta" && *bounds==Point::new(50.,48.))
    );
    app.paste_text(
        "test-display",
        TextPaste {
            at: Point::new(100., 100.),
            text: "alphabet".into(),
            plain: false,
            max_width: 30.,
        },
        measure,
        0.,
    );
    assert!(
        matches!(&app.boards()["test-display"].elements[1].content,Content::Text{text,bounds,..} if text=="alp\nhab\net" && *bounds==Point::new(30.,72.))
    );
    let before = app.boards()["test-display"].clone();
    app.paste_text(
        "test-display",
        TextPaste {
            at: Point::new(100., 100.),
            text: " \n\t ".into(),
            plain: false,
            max_width: 800.,
        },
        measure,
        0.,
    );
    assert_eq!(app.boards()["test-display"], before);
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
}

#[test]
fn pasting_text_finalizes_a_pending_frame_before_resolving_membership() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Frame), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    pointer(&mut app, 0, Phase::Move, Point::new(300., 300.), None);
    app.paste_text(
        "test-display",
        TextPaste {
            at: Point::new(100., 100.),
            text: "Inside".into(),
            plain: false,
            max_width: 800.,
        },
        |_| Point::new(60., 24.),
        0.,
    );
    let board = &app.boards()["test-display"];
    assert_eq!(board.elements.len(), 2);
    assert_eq!(
        board.elements[1].appearance.frame,
        Some(board.elements[0].appearance.id)
    );
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"].elements.len(), 1);
}

#[test]
fn new_text_uses_excalifont_and_legacy_text_keeps_native_font_when_reedited() {
    use crate::model::TextFont;
    assert_eq!(
        serde_json::from_str::<crate::model::Appearance>("{}")
            .unwrap()
            .text_font,
        TextFont::Native
    );
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Text), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(20., 20.), None);
    assert_eq!(app.text().unwrap().font, TextFont::Excalifont);
    app.update_text("Hello".into(), Point::new(60., 25.));
    app.finish(true, 0.);
    assert_eq!(
        app.boards()["test-display"].elements[0]
            .appearance
            .text_font,
        TextFont::Excalifont
    );
    let json = serde_json::to_string(&app.persisted_boards()).unwrap();
    let mut restored = Editor::new(
        InkStyle::from(&Settings::default()),
        serde_json::from_str(&json).unwrap(),
    );
    assert!(restored.edit_text_at("test-display", Point::new(40., 30.)));
    assert_eq!(restored.text().unwrap().font, TextFont::Excalifont);
    restored.finish(false, 0.);
    let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
    legacy["test-display"]["elements"][0]["appearance"]
        .as_object_mut()
        .unwrap()
        .remove("text_font");
    let mut restored = Editor::new(
        InkStyle::from(&Settings::default()),
        serde_json::from_value(legacy).unwrap(),
    );
    assert!(restored.edit_text_at("test-display", Point::new(40., 30.)));
    assert_eq!(restored.text().unwrap().font, TextFont::Native);
    restored.update_text("Edited legacy".into(), Point::new(100., 24.));
    restored.finish(true, 0.);
    assert_eq!(
        restored.boards()["test-display"].elements[0]
            .appearance
            .text_font,
        TextFont::Native
    );
}

#[test]
fn automatic_triangle_has_a_live_preview_and_commits_as_a_closed_polygon() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::AutoShape), 0.);
    for (phase, p) in [
        (Phase::Start, Point::new(20., 120.)),
        (Phase::Move, Point::new(80., 20.)),
        (Phase::Move, Point::new(140., 120.)),
        (Phase::Move, Point::new(20., 120.)),
    ] {
        pointer(&mut app, 0, phase, p, None);
    }
    let preview = app
        .drafts()
        .next()
        .unwrap()
        .preview
        .clone()
        .expect("triangle previews before release");
    assert!(
        matches!(&preview.content,Content::Stroke{tool:Tool::Line,points,..} if points.len()==4 && points.first()==points.last())
    );
    pointer(&mut app, 0, Phase::End, Point::new(20., 120.), None);
    assert_eq!(
        app.boards()["test-display"].elements[0].content,
        preview.content
    );
    app.edit(Edit::Undo, 0.);
    assert!(app.boards()["test-display"].elements.is_empty());
}

#[test]
fn alt_corner_resize_keeps_center_fixed_from_every_corner_and_undoes_once() {
    for corner in 0..4 {
        let mut app = editor();
        app.edit(Edit::Tool(Tool::Rectangle), 0.);
        pointer(&mut app, 0, Phase::Start, Point::new(40., 40.), None);
        pointer(&mut app, 0, Phase::End, Point::new(120., 100.), None);
        select(&mut app, Point::new(80., 40.));
        let before = app.boards()["test-display"].clone();
        let bounds = app.selection_bounds("test-display").unwrap();
        let center = before.elements[0].center();
        let handle = bounds.corners()[corner];
        let target = Point::new(
            center.x + 2. * (handle.x - center.x),
            center.y + 2. * (handle.y - center.y),
        );
        app.modifiers(false, true);
        pointer(&mut app, 0, Phase::Start, handle, None);
        pointer(
            &mut app,
            0,
            Phase::Move,
            Point::new((target.x + handle.x) / 2., (target.y + handle.y) / 2.),
            None,
        );
        pointer(&mut app, 0, Phase::End, target, None);
        let element = &app.boards()["test-display"].elements[0];
        assert_eq!(element.center(), center);
        let Content::Stroke { points, .. } = &element.content else {
            panic!()
        };
        assert_eq!(points[0].point, Point::new(0., 10.));
        assert_eq!(points[1].point, Point::new(160., 130.));
        app.edit(Edit::Undo, 0.);
        assert_eq!(app.boards()["test-display"], before);
    }
}

#[test]
fn alt_shift_resize_keeps_center_and_ratio_while_crossing_an_axis() {
    let mut app = editor();
    app.edit(Edit::Tool(Tool::Rectangle), 0.);
    pointer(&mut app, 0, Phase::Start, Point::new(40., 40.), None);
    pointer(&mut app, 0, Phase::End, Point::new(120., 100.), None);
    select(&mut app, Point::new(80., 40.));
    let before = app.boards()["test-display"].clone();
    let bounds = app.selection_bounds("test-display").unwrap();
    let center = before.elements[0].center();
    app.modifiers(true, true);
    pointer(&mut app, 0, Phase::Start, bounds.max, None);
    pointer(
        &mut app,
        0,
        Phase::End,
        Point::new(
            center.x - 2. * (bounds.max.x - center.x),
            center.y + 0.5 * (bounds.max.y - center.y),
        ),
        None,
    );
    let element = &app.boards()["test-display"].elements[0];
    assert_eq!(element.center(), center);
    let Content::Stroke { points, .. } = &element.content else {
        panic!()
    };
    assert_eq!(points[0].point, Point::new(160., 10.));
    assert_eq!(points[1].point, Point::new(0., 130.));
    app.edit(Edit::Undo, 0.);
    assert_eq!(app.boards()["test-display"], before);
}
