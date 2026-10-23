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

#[test]
fn switching_any_active_tool_back_to_pencil_clears_blockers_and_accepts_a_stroke() {
    for tool in Tool::ALL {
        let mut app = app(&Wake::default());
        stroke(&mut app, 1, 50.);
        app.choose_tool(tool);
        app.pointer(&display(), 0, Phase::Start, Point::new(50., 50.), None);
        app.pointer(&display(), 0, Phase::Move, Point::new(70., 70.), None);
        app.choose_tool(Tool::Pen);
        assert!(!app.passthrough(), "{tool:?} left pencil click-through");
        assert!(app.editor.text().is_none(), "{tool:?} left a text blocker");
        assert!(!app.editor.has_drafts(), "{tool:?} left an active gesture");
        assert!(app.toolbar_state.panel.is_none());
        let before = app
            .editor
            .boards()
            .get("test-display")
            .map_or(0, |b| b.elements.len());
        stroke(&mut app, 0, 500.);
        assert_eq!(
            app.editor.boards()["test-display"].elements.len(),
            before + 1,
            "{tool:?} -> pencil did not draw"
        );
    }
}

#[test]
fn switching_from_typed_canvas_text_to_pencil_commits_once_and_releases_text_input() {
    let mut app = app(&Wake::default());
    app.choose_tool(Tool::Text);
    app.pointer(&display(), 0, Phase::Start, Point::new(100., 100.), None);
    app.editor
        .update_text("On screen".into(), Point::new(90., 25.));
    app.choose_tool(Tool::Select);
    assert!(app.editor.text().is_none());
    assert_eq!(app.editor.boards()["test-display"].elements.len(), 1);
    app.choose_tool(Tool::Pen);
    stroke(&mut app, 0, 500.);
    assert_eq!(app.editor.boards()["test-display"].elements.len(), 2);
    app.editor.edit(Edit::Undo, app.now());
    assert_eq!(app.editor.boards()["test-display"].elements.len(), 1);
}

#[test]
fn clear_marks_closes_toolbox_preserves_pencil_and_undo_restores_marks() {
    let mut app = app(&Wake::default());
    stroke(&mut app, 0, 50.);
    stroke(&mut app, 0, 100.);
    let before = app.editor.boards()["test-display"].clone();
    app.toolbar_state.panel = Some(toolbar::Panel::Toolbox);
    // The Shift-click eraser route uses this clear-and-dismiss command.
    app.dispatch(Command::MenuAction(Action::Clear));
    assert_eq!(app.editor.tool(), Tool::Pen);
    assert!(app.toolbar_state.panel.is_none());
    assert!(app.editor.boards()["test-display"].elements.is_empty());
    app.dispatch(Command::Edit(Edit::Undo));
    assert_eq!(app.editor.boards()["test-display"], before);
    stroke(&mut app, 0, 500.);
    assert_eq!(
        app.editor.boards()["test-display"].elements.len(),
        before.elements.len() + 1
    );
}
