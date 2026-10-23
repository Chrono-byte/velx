use super::*;
impl View {
    #[allow(
        clippy::cast_precision_loss,
        clippy::too_many_lines,
        reason = "Logical pixel coordinates and text layout use f32; subpixel rounding is intentional. Keep the UI construction or protocol sequence together in execution order."
    )]
    pub(super) fn ink(
        &mut self,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(mut display) =
            self.app.read(cx).displays.iter().find(|d| d.key == key).cloned()
        else {
            return div().into_any_element();
        };
        display.scale = window.scale_factor();
        let down = display.clone();
        let moved = display.clone();
        let up = display.clone();
        let app = self.app.clone();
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
                        app.pointer(
                            &down,
                            0,
                            Phase::Start,
                            Point::new(
                                event.position.x.into(),
                                event.position.y.into(),
                            ),
                            None,
                        )
                    });
                }),
            )
            .on_mouse_move(cx.listener(
                move |view, event: &MouseMoveEvent, _, cx| {
                    if !event.dragging() {
                        return;
                    }
                    // Pointer motion changes this monitor's draft only. Notify this
                    // view once; waking the app also reconciles and redraws every
                    // other monitor and the toolbar for the same sample.
                    view.app.update(cx, |app, _| {
                        app.pointer(
                            &moved,
                            0,
                            Phase::Move,
                            Point::new(
                                event.position.x.into(),
                                event.position.y.into(),
                            ),
                            None,
                        )
                    });
                    cx.notify();
                },
            ))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseUpEvent, _, cx| {
                    view.change(cx, |app| {
                        app.pointer(
                            &up,
                            0,
                            Phase::End,
                            Point::new(
                                event.position.x.into(),
                                event.position.y.into(),
                            ),
                            None,
                        )
                    })
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, _, _, cx| {
                    view.change(cx, |app| app.choose_tool(Tool::Cursor))
                }),
            )
            .on_scroll_wheel(cx.listener(
                |view, event: &ScrollWheelEvent, _, cx| {
                    let delta = event.delta.pixel_delta(px(16.)).y;
                    view.change(cx, |app| {
                        app.size_delta(if delta > px(0.) {
                            1
                        } else {
                            -1
                        })
                    });
                },
            ))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    view.change(cx, |app| {
                        for display in app.displays.clone() {
                            app.pointer(
                                &display,
                                0,
                                Phase::Cancel,
                                Point::new(0., 0.),
                                None,
                            );
                        }
                        app.finish_input(false);
                        app.choose_tool(Tool::Cursor);
                    });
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
                        Background::White => window.paint_quad(
                            PaintQuad::new(bounds).background(rgb(0xffffff)),
                        ),
                        Background::Black => window.paint_quad(
                            PaintQuad::new(bounds).background(rgb(0)),
                        ),
                    },
                )
                .absolute()
                .size_full(),
            );
            let now = state.now();
            if let Some(board) = state.editor.boards().get(&key) {
                for element in &board.elements {
                    root = root.child(render::surface(
                        self.render_cache.clone(),
                        element.clone(),
                        None,
                        now,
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
                    ));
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
                        let scale =
                            if app.desktop.as_ref().is_some_and(
                                crate::platform::Desktop::is_wayland,
                            ) {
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
                    if let Some((d, start, end)) = app.capture.selection()
                        && d == &key
                    {
                        let rect = Bounds::new(
                            point(
                                px(start.x.min(end.x)),
                                px(start.y.min(end.y)),
                            ),
                            size(
                                px((end.x - start.x).abs()),
                                px((end.y - start.y).abs()),
                            ),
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
        self.text_editor(root, &display_key, window, cx).into_any_element()
    }
}
