use super::*;

pub(super) fn text_bounds(
    text: &str,
    font_size: f32,
    text_font: crate::model::TextFont,
    text_system: &gpui::WindowTextSystem,
) -> Point {
    let width = text
        .split('\n')
        .map(|line| {
            let run = TextRun {
                len: line.len(),
                font: font(text_font.family()),
                ..Default::default()
            };
            f32::from(
                text_system
                    .shape_line(line.to_owned().into(), px(font_size), &[run])
                    .width(),
            )
        })
        .fold(0.0, f32::max);
    Point::new(
        width,
        text.split('\n').fold(0.0, |count, _| count + 1.0) * font_size * text_font.line_height(),
    )
}
impl View {
    #[allow(
        clippy::cast_precision_loss,
        clippy::too_many_lines,
        reason = "Drawing coordinates and text layout use floating point pixel precision. Keep the drawing interaction sequence together in execution order."
    )]
    pub(super) fn text_editor(
        &mut self,
        mut root: Stateful<Div>,
        display_key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if let Some(edit) = self.app.read(cx).editor.text()
            && edit.display == display_key
        {
            let at = self
                .app
                .read(cx)
                .editor
                .viewport(display_key)
                .screen(edit.at);
            let viewport = self.app.read(cx).editor.viewport(display_key);
            let zoom = viewport.zoom;
            let edit_id = edit.id;
            let note = edit.note;
            let bounds = edit.bounds;
            let color = edit
                .original
                .as_ref()
                .map_or_else(|| self.app.read(cx).editor.style().color, |e| e.color);
            let [r, g, b] = color;
            let color = rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
            let font_size = edit.font_size;
            let text_font = edit.font;
            let note_lines = if note {
                crate::geometry::wrap_text(&edit.text, (bounds.x - 32.).max(1.), |line| {
                    text_bounds(line, font_size, text_font, window.text_system()).x
                })
                .len()
            } else {
                0
            };
            let inset = if note { 16. } else { 0. };
            let top = if note {
                16. + ((bounds.y - 52. - note_lines as f32 * font_size * text_font.line_height())
                    / 2.)
                    .max(0.)
            } else {
                0.
            };
            let at = Point::new(at.x + inset * zoom, at.y + top * zoom);
            let width = if note {
                (bounds.x - 32.).max(font_size)
            } else {
                (bounds.x + font_size).max(font_size)
            };
            let height = (bounds.y - top).max(font_size * text_font.line_height());
            let backdrop = if note {
                let mut element = edit.original.as_ref().map_or_else(
                    || crate::model::Element {
                        content: crate::model::Content::Text {
                            at: edit.at,
                            text: String::new(),
                            font_size,
                            bounds,
                        },
                        color: [r, g, b],
                        width: 1.,
                        fade: Fade::Off,
                        created: 0.,
                        appearance: crate::model::Appearance {
                            note: true,
                            fill: Some([255, 223, 107]),
                            text_font,
                            ..Default::default()
                        },
                    },
                    |e| e.as_ref().clone(),
                );
                element.content = crate::model::Content::Text {
                    at: edit.at,
                    text: String::new(),
                    font_size,
                    bounds,
                };
                Some(std::sync::Arc::new(element))
            } else {
                None
            };
            let initial_text = edit.text.clone();
            let id: SharedString = format!("ink-text-{}", edit.id).into();
            let state =
                gpui_elements::editable_text::EditableTextState::use_keyed(id.clone(), window, cx);
            if self
                .text_subscription
                .as_ref()
                .is_none_or(|(id, _)| *id != state.entity_id())
            {
                state.update(cx, |state, cx| state.emplace(&initial_text, cx));
                window.focus(&state.read(cx).focus_handle(cx), cx);
                let app = self.app.clone();
                let subscription = cx.subscribe_in(
                    &state,
                    window,
                    move |_, state, _: &gpui_elements::editable_text::TextChanged, window, cx| {
                        let text = state.read(cx).as_str().to_owned();
                        let Some(edit) = app.read(cx).editor.text() else {
                            return;
                        };
                        if edit.id != edit_id {
                            return;
                        }
                        let mut font_size = edit.font_size;
                        let text_font = edit.font;
                        let bounds = if edit.note {
                            let width = edit.bounds.x.max(75.);
                            font_size = (28. * width / 250.).clamp(16., 512.);
                            let lines = loop {
                                let lines =
                                    crate::geometry::wrap_text(&text, width - 32., |line| {
                                        text_bounds(
                                            line,
                                            font_size,
                                            text_font,
                                            window.text_system(),
                                        )
                                        .x
                                    });
                                if lines.len() as f32 * font_size * text_font.line_height()
                                    <= edit.bounds.y - 52.
                                    || font_size <= 16.
                                {
                                    break lines;
                                }
                                font_size = (font_size - 2.).max(16.);
                            };
                            Point::new(
                                width,
                                250_f32.max(
                                    lines.len() as f32 * font_size * text_font.line_height() + 52.,
                                ),
                            )
                        } else {
                            text_bounds(&text, font_size, text_font, window.text_system())
                        };
                        app.update(cx, |app, cx| {
                            app.editor.update_text_layout(text, bounds, font_size);
                            cx.notify();
                        });
                    },
                );
                self.text_subscription = Some((state.entity_id(), subscription));
            }
            if let Some(backdrop) = backdrop {
                root = root.child(render::surface(
                    self.render_cache.clone(),
                    backdrop,
                    None,
                    0.,
                    render::ScenePaint {
                        viewport,
                        background: self.app.read(cx).preferences.background,
                    },
                    None,
                ));
            }
            let input = gpui_elements::editable_text::text_area(id)
                .text_size(px(font_size * zoom))
                .line_height(px(font_size * text_font.line_height() * zoom))
                .font_family(text_font.family())
                .text_color(color)
                .caret_color(palette::FromColor::from_color(color))
                .state(state.downgrade())
                .w(px(width * zoom))
                .h(px(height * zoom));
            let input = if note {
                input.whitespace_normal()
            } else {
                input.whitespace_nowrap()
            };
            root = root.child(
                div()
                    .absolute()
                    .capture_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                        let commit = (event.keystroke.modifiers.control
                            || event.keystroke.modifiers.platform)
                            && event.keystroke.key == "enter";
                        if commit || event.keystroke.key == "escape" {
                            view.dispatch(cx, Command::Finish(commit));
                            window.focus(&view.focus, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .on_mouse_down_out(cx.listener(
                        move |view, _event: &MouseDownEvent, window, cx| {
                            if view
                                .app
                                .read(cx)
                                .editor
                                .text()
                                .is_some_and(|edit| edit.id == edit_id)
                            {
                                view.dispatch(cx, Command::Finish(true));
                                window.focus(&view.focus, cx);
                            }
                        },
                    ))
                    .left(px(at.x))
                    .top(px(at.y))
                    .child(input),
            );
        } else {
            self.text_subscription = None;
        }
        root
    }
}
