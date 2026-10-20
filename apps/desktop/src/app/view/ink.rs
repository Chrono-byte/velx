use super::*;
impl View {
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
        let render_cache = self.render_cache.clone();
        let root = div()
            .id("ink")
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
                            Point::new(event.position.x.into(), event.position.y.into()),
                            None,
                        )
                    });
                }),
            )
            .on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
                view.change(cx, |app| {
                    app.pointer(
                        &moved,
                        0,
                        Phase::Move,
                        Point::new(event.position.x.into(), event.position.y.into()),
                        None,
                    )
                })
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseUpEvent, _, cx| {
                    view.change(cx, |app| {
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
                let delta = event.delta.pixel_delta(px(16.)).y;
                view.change(cx, |app| {
                    app.size_delta(if delta > px(0.) { 1 } else { -1 })
                });
            }))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    view.change(cx, |app| {
                        for display in app.displays.clone() {
                            app.pointer(&display, 0, Phase::Cancel, Point::new(0., 0.), None);
                        }
                        app.finish_input(false);
                        app.choose_tool(Tool::Cursor);
                    });
                }
            }))
            .child(
                canvas(
                    move |_, _, _| {},
                    move |bounds, _, window, cx| {
                        app.update(cx, |app, cx| {
                            let now = app.now();
                            let mut render_cache = render_cache.borrow_mut();
                            render_cache.prune();
                            if app.ink_visible {
                                match app.preferences.background {
                                    Background::Desktop => {}
                                    Background::White => window.paint_quad(
                                        PaintQuad::new(bounds).background(rgb(0xffffff)),
                                    ),
                                    Background::Black => {
                                        window.paint_quad(PaintQuad::new(bounds).background(rgb(0)))
                                    }
                                }
                                if let Some(board) = app.editor.boards().get(&key) {
                                    for element in &board.elements {
                                        render_cache.element(
                                            window,
                                            cx,
                                            bounds.origin,
                                            element,
                                            now,
                                        );
                                    }
                                }
                                for draft in app.editor.drafts().filter(|d| d.display == key) {
                                    if app.editor.tool() != Tool::Eraser {
                                        render::element(
                                            window,
                                            cx,
                                            bounds.origin,
                                            &draft.element,
                                            draft.element.created,
                                        );
                                    }
                                }
                            }
                            if app.preferences.cursor_halo
                                && let Some(cursor) = app.cursor
                            {
                                let scale = if app.desktop.as_ref().is_some_and(|d| d.is_wayland())
                                {
                                    1.0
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
                        });
                    },
                )
                .size_full(),
            );
        self.text_editor(root, &display.key, window, cx)
            .into_any_element()
    }
}
