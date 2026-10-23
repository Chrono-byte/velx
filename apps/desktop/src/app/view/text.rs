use super::*;

fn text_bounds(text: &str, font_size: f32, window: &Window) -> Point {
    let width = text
        .split('\n')
        .map(|line| {
            let run = TextRun {
                len: line.len(),
                font: font("sans-serif"),
                ..Default::default()
            };
            f32::from(
                window
                    .text_system()
                    .shape_line(line.to_owned().into(), px(font_size), &[run])
                    .width(),
            )
        })
        .fold(0.0, f32::max);
    Point::new(
        width,
        text.split('\n').fold(0.0, |count, _| count + 1.0) * font_size * 1.2,
    )
}
impl View {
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
            let at = edit.at;
            let font_size =
                self.app.read(cx).editor.style().size(Tool::Text).font_size();
            let id: SharedString = format!("ink-text-{}", edit.id).into();
            let state =
                gpui_elements::editable_text::EditableTextState::use_keyed(
                    id.clone(),
                    window,
                    cx,
                );
            if self
                .text_subscription
                .as_ref()
                .is_none_or(|(id, _)| *id != state.entity_id())
            {
                window.focus(&state.read(cx).focus_handle(cx), cx);
                let app = self.app.clone();
                let subscription = cx.subscribe_in(
                    &state,
                    window,
                    move |_,
                          state,
                          _: &gpui_elements::editable_text::TextChanged,
                          window,
                          cx| {
                        let text = state.read(cx).as_str().to_owned();
                        let font_size = app
                            .read(cx)
                            .editor
                            .style()
                            .size(Tool::Text)
                            .font_size();
                        let bounds = text_bounds(&text, font_size, window);
                        app.update(cx, |app, _| {
                            app.editor.update_text(text, bounds);
                        });
                    },
                );
                self.text_subscription =
                    Some((state.entity_id(), subscription));
            }
            root = root.child(
                div()
                    .absolute()
                    .on_key_down(cx.listener(
                        |view, event: &KeyDownEvent, _, cx| {
                            if event.keystroke.modifiers.control
                                && event.keystroke.key == "enter"
                            {
                                view.dispatch(cx, Command::Finish(true));
                                cx.stop_propagation();
                            }
                        },
                    ))
                    .left(px(at.x))
                    .top(px(at.y))
                    .w(px(300.))
                    .p_2()
                    .bg(rgb(0x20252b))
                    .text_color(rgb(0xf4f6f8))
                    .child(
                        gpui_elements::editable_text::text_area(id)
                            .text_size(px(font_size))
                            .state(state.downgrade())
                            .min_h(px(60.))
                            .w_full(),
                    )
                    .child(self.button(
                        "Save",
                        false,
                        cx,
                        Command::Finish(true),
                    ))
                    .child(self.button(
                        "Cancel",
                        false,
                        cx,
                        Command::Finish(false),
                    )),
            );
        }
        root
    }
}
