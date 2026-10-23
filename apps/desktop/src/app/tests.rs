use super::*;
fn display() -> Display {
    Display {
        id: 1,
        primary: true,
        key: "test-display".into(),
        title: "test-overlay".into(),
        x: -1920,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    }
}
fn app(ctx: &Wake) -> App {
    let mut editor = Editor::new(InkStyle::from(&Settings::default()), BTreeMap::new());
    editor.edit(Edit::Tool(Tool::Pen), 0.0);
    App {
        ctx: ctx.clone(),
        editor,
        preferences: Preferences::from(&Settings::default()),
        ink_visible: true,
        ghost: false,
        toolbar_state: toolbar::State::default(),
        popout: None,
        displays: vec![display()],
        selected: 0,
        desktop: None,
        hotkeys: None,
        hotkey_errors: Vec::new(),
        capture: capture::Capture::default(),
        screenshot_folder: "screenshots".into(),
        status: String::new(),
        start: Instant::now(),
        cursor: None,
    }
}
fn stroke(app: &mut App, id: u64, x: f32) {
    app.pointer(
        &display(),
        id,
        Phase::Start,
        Point::new(x, 10.0),
        Some(0.25),
    );
    app.pointer(&display(), id, Phase::Move, Point::new(x, 60.0), Some(0.75));
    app.pointer(&display(), id, Phase::End, Point::new(x, 100.0), Some(0.5));
}
#[test]
fn ghost_mode_requires_a_registered_recovery_shortcut() {
    let ctx = Wake::default();
    let mut app = app(&ctx);
    app.action(Action::Ghost);
    assert!(!app.ghost);
    assert!(!app.status.is_empty());
}
#[test]
fn snapshots_preserve_active_input_and_save_only_permanent_committed_marks() {
    let mut app = app(&Wake::default());
    stroke(&mut app, 1, 50.0);
    app.editor.edit(Edit::Fade(Fade::Shortest), app.now());
    stroke(&mut app, 2, 70.0);
    app.pointer(&display(), 3, Phase::Start, Point::new(90.0, 20.0), None);
    assert!(app.snapshot().boards.is_empty());
    app.preferences.save_ink = true;
    let saved = app.snapshot();
    assert_eq!(app.editor.drafts().count(), 1);
    assert_eq!(saved.boards["test-display"].elements.len(), 1);
    assert_eq!(saved.boards["test-display"].elements[0].fade, Fade::Off);
}
#[test]
fn pointer_tool_ignores_stale_ink_events_and_pen_claims_input_directly() {
    let mut app = app(&Wake::default());
    app.choose_tool(Tool::Cursor);
    assert!(app.passthrough());
    stroke(&mut app, 0, 50.0);
    assert!(app.editor.boards().is_empty());
    app.choose_tool(Tool::Pen);
    assert!(!app.passthrough());
    stroke(&mut app, 0, 50.0);
    assert_eq!(app.editor.boards()["test-display"].elements.len(), 1);
}
