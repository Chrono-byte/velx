use super::*;
impl View {
    #[allow(
        clippy::cast_precision_loss,
        clippy::too_many_lines,
        reason = "Logical pixel coordinates and text layout use f32; subpixel rounding is intentional. Keep the UI construction or protocol sequence together in execution order."
    )]
    #[allow(
        clippy::unwrap_used,
        reason = "Earlier guards establish that the drawing state and point collections are present."
    )]
    pub(super) fn ink(
        &mut self,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(mut display) = self
            .app
            .read(cx)
            .displays
            .iter()
            .find(|d| d.key == key)
            .cloned()
        else {
            return div().into_any_element();
        };
        display.scale = window.scale_factor();
        let down = display.clone();
        let moved = display.clone();
        let up = display.clone();
        let app = self.app.clone();
        let keyboard_display = key.clone();
        let mut root = div()
            .id("ink")
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    window.focus(&view.focus, cx);
                    view.change(cx, |app| {
                        app.editor
                            .modifiers(event.modifiers.shift, event.modifiers.alt);
                        if event.click_count > 1 && app.editor.tool().is_selection() {
                            let at = app.editor.viewport(&down.key).scene(Point::new(
                                event.position.x.into(),
                                event.position.y.into(),
                            ));
                            if app.editor.edit_text_at(&down.key, at) {
                                return;
                            }
                        }
                        if event.click_count > 1
                            && matches!(app.editor.tool(), Tool::Line | Tool::Arrow)
                        {
                            app.editor.edit(Edit::FinishPath, app.now());
                            return;
                        }
                        app.pointer(
                            &down,
                            0,
                            Phase::Start,
                            Point::new(event.position.x.into(), event.position.y.into()),
                            None,
                        )
                    });
                }),
            )
            .on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
                if !event.dragging()
                    && !matches!(view.app.read(cx).editor.tool(), Tool::Line | Tool::Arrow)
                {
                    return;
                }
                // Pointer motion changes this monitor's draft only. Notify this
                // view once; waking the app also reconciles and redraws every
                // other monitor and the toolbar for the same sample.
                view.app.update(cx, |app, _| {
                    app.editor
                        .modifiers(event.modifiers.shift, event.modifiers.alt);
                    app.pointer(
                        &moved,
                        0,
                        Phase::Move,
                        Point::new(event.position.x.into(), event.position.y.into()),
                        None,
                    )
                });
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseUpEvent, _, cx| {
                    view.change(cx, |app| {
                        app.editor
                            .modifiers(event.modifiers.shift, event.modifiers.alt);
                        app.pointer(
                            &up,
                            0,
                            Phase::End,
                            Point::new(event.position.x.into(), event.position.y.into()),
                            None,
                        )
                    })
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, _, _, cx| view.change(cx, |app| app.choose_tool(Tool::Cursor))),
            )
            .on_scroll_wheel(cx.listener(|view, event: &ScrollWheelEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(16.));
                let Surface::Ink(display) = &view.surface else {
                    return;
                };
                view.change(cx, |app| {
                    if event.modifiers.control || event.modifiers.platform {
                        app.editor.zoom(
                            display,
                            Point::new(event.position.x.into(), event.position.y.into()),
                            (f32::from(delta.y) * 0.005).exp(),
                        );
                    } else if !app.editor.has_drafts() && app.editor.text().is_none() {
                        app.editor
                            .pan(display, Point::new(delta.x.into(), delta.y.into()));
                    }
                });
            }))
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if view.app.read(cx).editor.text().is_some() && key != "escape" {
                    return;
                }
                let modifiers = event.keystroke.modifiers;
                let command = modifiers.control || modifiers.platform;
                let step = if modifiers.shift { 10. } else { 1. };
                let edit = match key {
                    "enter" => Some(Edit::FinishPath),
                    "a" if command => Some(Edit::SelectAll),
                    "d" if command => Some(Edit::DuplicateSelected),
                    "z" if command && modifiers.shift => Some(Edit::Redo),
                    "z" if command => Some(Edit::Undo),
                    "y" if command => Some(Edit::Redo),
                    "backspace" | "delete" => Some(Edit::DeleteSelected),
                    "left" => Some(Edit::Nudge(Point::new(-step, 0.))),
                    "right" => Some(Edit::Nudge(Point::new(step, 0.))),
                    "up" => Some(Edit::Nudge(Point::new(0., -step))),
                    "down" => Some(Edit::Nudge(Point::new(0., step))),
                    _ => None,
                };
                if key == "v" && command && !modifiers.alt {
                    let pointer = window.mouse_position();
                    view.paste_canvas(
                        keyboard_display.clone(),
                        Point::new(pointer.x.into(), pointer.y.into()),
                        modifiers.shift,
                        window.bounds().size.width.into(),
                        cx,
                    );
                    cx.stop_propagation();
                } else if matches!(key, "space" | " ") && !command && !modifiers.alt {
                    view.change(cx, |app| app.editor.pan_modifier(true));
                    cx.stop_propagation();
                } else if key == "0" && command {
                    view.change(cx, |app| app.editor.reset_viewport(&keyboard_display));
                    cx.stop_propagation();
                } else if let Some(edit) = edit {
                    view.change(cx, |app| {
                        app.editor.selection_display(&keyboard_display);
                        app.editor.edit(edit, app.now());
                    });
                    cx.stop_propagation();
                } else if !command
                    && !modifiers.alt
                    && Tool::shortcut(key, modifiers.shift).is_some()
                {
                    let tool = Tool::shortcut(key, modifiers.shift).unwrap();
                    view.dispatch(cx, Command::Action(Action::Tool(tool)));
                    cx.stop_propagation();
                } else if key == "escape" {
                    view.change(cx, |app| {
                        for display in app.displays.clone() {
                            app.pointer(&display, 0, Phase::Cancel, Point::new(0., 0.), None);
                        }
                        app.finish_input(false);
                        app.choose_tool(Tool::Cursor);
                    });
                }
            }))
            .on_key_up(cx.listener(|view, event: &KeyUpEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "space" | " ") {
                    view.change(cx, |app| app.editor.pan_modifier(false));
                }
            }));
        let state = self.app.read(cx);
        self.render_cache.borrow_mut().prune(
            state.editor.drafts().map(|d| d.id),
            state
                .editor
                .boards()
                .get(&key)
                .into_iter()
                .flat_map(|board| board.elements.iter()),
        );
        if state.ink_visible {
            let background = state.preferences.background;
            root = root.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| match background {
                        Background::Desktop => {}
                        Background::White => {
                            window.paint_quad(PaintQuad::new(bounds).background(rgb(0xffffff)))
                        }
                        Background::Black => {
                            window.paint_quad(PaintQuad::new(bounds).background(rgb(0)))
                        }
                    },
                )
                .absolute()
                .size_full(),
            );
            let now = state.now();
            if let Some(board) = state.editor.boards().get(&key) {
                for element in &board.elements {
                    if state
                        .editor
                        .text()
                        .and_then(|edit| edit.original.as_ref())
                        .is_some_and(|original| std::sync::Arc::ptr_eq(original, element))
                    {
                        continue;
                    }
                    root = root.child(render::surface(
                        self.render_cache.clone(),
                        element.clone(),
                        None,
                        now,
                        render::ScenePaint {
                            viewport: state.editor.viewport(&key),
                            background: state.preferences.background,
                        },
                        state.editor.frame_clip(&key, element),
                    ));
                }
            }
            for draft in state.editor.drafts().filter(|d| d.display == key) {
                if state.editor.tool() != Tool::Eraser {
                    root = root.child(render::surface(
                        self.render_cache.clone(),
                        draft.element.clone(),
                        Some(draft.id),
                        draft.element.created,
                        render::ScenePaint {
                            viewport: state.editor.viewport(&key),
                            background: state.preferences.background,
                        },
                        None,
                    ));
                    if let Some(preview) = &draft.preview {
                        root = root.child(render::surface(
                            self.render_cache.clone(),
                            preview.clone(),
                            None,
                            preview.created,
                            render::ScenePaint {
                                viewport: state.editor.viewport(&key),
                                background: state.preferences.background,
                            },
                            None,
                        ));
                    }
                }
            }
        }
        let display_key = display.key.clone();
        root = root.child(
            canvas(
                |_, _, _| {},
                move |_, _, window, cx| {
                    let app = app.read(cx);
                    if app.preferences.cursor_halo
                        && let Some(cursor) = app.cursor
                    {
                        let scale = if app
                            .desktop
                            .as_ref()
                            .is_some_and(crate::platform::Desktop::is_wayland)
                        {
                            1.
                        } else {
                            display.scale
                        };
                        let at = point(
                            px((cursor.x - display.x as f32) / scale),
                            px((cursor.y - display.y as f32) / scale),
                        );
                        window.paint_quad(
                            PaintQuad::new(Bounds::new(
                                at - point(px(12.), px(12.)),
                                size(px(24.), px(24.)),
                            ))
                            .background(rgba(0xffcc0030))
                            .corner_radii(px(12.)),
                        );
                    }
                    if app.ink_visible {
                        let viewport = app.editor.viewport(&key);
                        for outline in app.editor.laser_outlines(&key, app.now()) {
                            render::paint_outline(
                                window,
                                &outline
                                    .iter()
                                    .map(|p| viewport.screen(*p))
                                    .collect::<Vec<_>>(),
                                rgb(0xff0000),
                            );
                        }
                        if let Some(lasso) = app.editor.selection_lasso(&key) {
                            render::paint_line(
                                window,
                                &lasso
                                    .iter()
                                    .map(|p| viewport.screen(*p))
                                    .collect::<Vec<_>>(),
                                rgb(0x46d9cb),
                                1.,
                            );
                        }
                        let marquee = app.editor.selection_marquee(&key);
                        if let Some(selection) = marquee
                            .or_else(|| app.editor.selection_bounds(&key))
                            .filter(|_| app.editor.text().is_none())
                        {
                            let min = viewport.screen(selection.min);
                            let max = viewport.screen(selection.max);
                            let rect = Bounds::new(
                                point(px(min.x), px(min.y)),
                                size(px(max.x - min.x), px(max.y - min.y)),
                            );
                            window.paint_quad(
                                PaintQuad::new(rect)
                                    .background(if marquee.is_some() {
                                        rgba(0x46d9cb18)
                                    } else {
                                        rgba(0)
                                    })
                                    .border_color(rgb(0x46d9cb))
                                    .border_style(BorderStyle::Solid)
                                    .border_widths(px(1.)),
                            );
                            if marquee.is_none() {
                                let mut handles = selection.corners().to_vec();
                                if app.editor.selection_rotates(&key) {
                                    let handle = selection.rotation_handle(viewport.zoom);
                                    let rotation = viewport.screen(handle);
                                    render::paint_line(
                                        window,
                                        &[Point::new((min.x + max.x) / 2., min.y), rotation],
                                        rgb(0x46d9cb),
                                        1.,
                                    );
                                    handles.push(handle);
                                }
                                handles.extend(app.editor.selection_vertices(&key));
                                for corner in handles {
                                    let corner = viewport.screen(corner);
                                    window.paint_quad(
                                        PaintQuad::new(Bounds::new(
                                            point(px(corner.x - 4.), px(corner.y - 4.)),
                                            size(px(8.), px(8.)),
                                        ))
                                        .background(rgb(0x20252b))
                                        .border_color(rgb(0x46d9cb))
                                        .border_style(BorderStyle::Solid)
                                        .border_widths(px(1.)),
                                    );
                                }
                            }
                        }
                    }
                    if let Some((d, start, end)) = app.capture.selection()
                        && d == &key
                    {
                        let rect = Bounds::new(
                            point(px(start.x.min(end.x)), px(start.y.min(end.y))),
                            size(px((end.x - start.x).abs()), px((end.y - start.y).abs())),
                        );
                        window.paint_quad(
                            PaintQuad::new(rect)
                                .border_color(rgb(0x46d9cb))
                                .border_style(BorderStyle::Solid)
                                .border_widths(px(2.)),
                        );
                    }
                },
            )
            .absolute()
            .size_full(),
        );
        self.text_editor(root, &display_key, window, cx)
            .into_any_element()
    }
}
