use super::*;

const COLORS: [[u8; 3]; 24] = [
    [255, 0, 0],
    [255, 128, 0],
    [255, 255, 0],
    [128, 255, 0],
    [0, 128, 0],
    [0, 255, 128],
    [0, 255, 255],
    [0, 128, 255],
    [0, 0, 255],
    [128, 0, 255],
    [255, 0, 255],
    [255, 0, 128],
    [255, 255, 255],
    [192, 192, 192],
    [96, 96, 96],
    [0, 0, 0],
    [128, 0, 0],
    [128, 64, 0],
    [128, 128, 0],
    [0, 64, 0],
    [0, 64, 128],
    [64, 0, 128],
    [128, 0, 64],
    [255, 192, 203],
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Panel {
    Fade,
    Shape,
    Size,
    Color,
    Board,
    Menu,
    CustomColor,
    Status,
}
impl Panel {
    pub(in crate::app) fn size(self) -> gpui::Size<Pixels> {
        let (width, height) = match self {
            Self::Shape => (352., 64.),
            Self::Size | Self::Fade => (352., 88.),
            Self::Color => (272., 184.),
            Self::CustomColor => (272., 280.),
            Self::Board => (280., 176.),
            Self::Menu => (214., 336.),
            Self::Status => (310., 144.),
        };
        size(px(width), px(height))
    }
}
pub(in crate::app) struct State {
    pub panel: Option<Panel>,
    collapsed: bool,
    shape: Tool,
    pub(in crate::app) picker: super::color_picker::Picker,
}
impl Default for State {
    fn default() -> Self {
        Self {
            panel: None,
            collapsed: false,
            shape: Tool::Line,
            picker: super::color_picker::Picker::from_rgb([255, 0, 0]),
        }
    }
}
impl State {
    pub(in crate::app) fn size(&self) -> gpui::Size<Pixels> {
        size(px(if self.collapsed { 72. } else { 472. }), px(56.))
    }
    /// Width of the transparent window frame hosting the bar. GPUI renders
    /// tooltips inside the window surface, so give them room on the right; the
    /// input region still follows `size()`, keeping the slack click-through.
    pub(in crate::app) fn frame_size(&self) -> gpui::Size<Pixels> {
        size(self.size().width + px(240.), px(56.))
    }
    pub(in crate::app) fn collapse(&mut self) {
        self.collapsed = !self.collapsed;
        self.panel = None;
    }
    pub fn selected_tool(&mut self, tool: Tool) {
        if tool.is_shape() || tool == Tool::Text {
            self.shape = tool;
        }
        self.panel = None;
    }
    pub(in crate::app) fn toggle(&mut self, panel: Panel) {
        self.panel = (self.panel != Some(panel)).then_some(panel);
    }
}
impl View {
    pub(in crate::app) fn button(
        &self,
        label: impl Into<SharedString>,
        selected: bool,
        cx: &mut Context<Self>,
        command: Command,
    ) -> Stateful<Div> {
        let label = label.into();
        div()
            .id(label.clone())
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .aria_selected(selected)
            .tab_index(0)
            .focus(|s| s.bg(rgb(0x3a5f64)))
            .px_2()
            .py_1()
            .flex_shrink_0()
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .bg(if selected {
                rgb(0x205b58)
            } else {
                rgb(0x242a31)
            })
            .hover(|s| s.bg(rgb(0x35434b)))
            .text_color(rgb(0xf2f5f7))
            .child(label)
            .on_click(cx.listener(move |view, _, _, cx| view.dispatch(cx, command)))
    }
    fn icon_button(
        &self,
        name: &'static str,
        label: &'static str,
        selected: bool,
        cx: &mut Context<Self>,
        command: Command,
    ) -> Stateful<Div> {
        div()
            .id(label)
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .tab_index(0)
            .focus(|s| s.bg(rgb(0x3a5f64)))
            .relative()
            .size(px(34.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_lg()
            .cursor_pointer()
            .bg(if selected {
                rgb(0x205b58)
            } else {
                rgb(0x20252b)
            })
            .hover(|s| s.bg(rgb(0x35434b)))
            .tooltip(move |_, cx| cx.new(|_| TooltipText(label)).into())
            .child(
                div()
                    .font_family("lucide")
                    .text_size(px(18.))
                    .child(icons::icon(name).to_string()),
            )
            .on_click(cx.listener(move |view, _, _, cx| view.dispatch(cx, command)))
    }
    pub(in crate::app) fn toolbar(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let app = self.app.read(cx);
        let tool = app.editor.tool();
        let collapsed = app.toolbar_state.collapsed;
        let bar_width = app.toolbar_state.size().width;
        let shape = app.toolbar_state.shape;
        let [r, g, b] = app.editor.style().color;
        let ink_color = rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
        let mut row = div()
            .id("toolbar")
            .tab_group()
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    view.dispatch(cx, Command::Dismiss);
                    cx.stop_propagation();
                } else if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .flex()
            .items_center()
            .w(bar_width)
            .gap(px(5.))
            .h(px(56.))
            .flex_shrink_0()
            .px(px(8.))
            .rounded_xl()
            .bg(rgb(0x20252b))
            .border_1()
            .border_color(rgb(0x3b444e))
            .text_color(rgb(0xf2f5f7))
            .child(
                div()
                    .id("move-toolbar")
                    .cursor_move()
                    .w(px(14.))
                    .child("⠿")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|view, _, window, cx| {
                            view.dispatch(cx, Command::ClosePanel);
                            window.start_window_move();
                        }),
                    ),
            )
            .child(self.icon_button(
                if collapsed {
                    "chevron-right"
                } else {
                    "chevron-left"
                },
                "Collapse toolbar",
                false,
                cx,
                Command::CollapseToolbar,
            ));
        if !collapsed {
            row = row
                .child(self.icon_button(
                    "mouse-pointer-2",
                    "Pointer",
                    tool == Tool::Cursor,
                    cx,
                    Command::Action(Action::Tool(Tool::Cursor)),
                ))
                .child(self.icon_button(
                    "pencil",
                    "Pen",
                    tool == Tool::Pen,
                    cx,
                    Command::Action(Action::Tool(Tool::Pen)),
                ))
                .child(self.icon_button(
                    "highlighter",
                    "Highlighter",
                    tool == Tool::Highlighter,
                    cx,
                    Command::Action(Action::Tool(Tool::Highlighter)),
                ))
                .child(self.icon_button(
                    "shapes",
                    "Shapes and text",
                    tool.is_shape() || tool == Tool::Text,
                    cx,
                    Command::ShapePanel(shape),
                ))
                .child(self.icon_button(
                    "eraser",
                    "Eraser",
                    tool == Tool::Eraser,
                    cx,
                    Command::Action(Action::Tool(Tool::Eraser)),
                ))
                .child(self.icon_button(
                    "circle-dot",
                    "Stroke size",
                    false,
                    cx,
                    Command::TogglePanel(Panel::Size),
                ))
                .child(
                    self.icon_button(
                        "palette",
                        "Ink color",
                        false,
                        cx,
                        Command::TogglePanel(Panel::Color),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(px(3.))
                            .bottom(px(3.))
                            .size(px(7.))
                            .rounded_full()
                            .bg(ink_color),
                    ),
                )
                .child(
                    div()
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|view, _, _, cx| view.dispatch(cx, Command::Redo)),
                        )
                        .child(self.icon_button(
                            "undo-2",
                            "Undo · Right-click for redo",
                            false,
                            cx,
                            Command::Action(Action::Undo),
                        )),
                )
                .child(self.icon_button(
                    "camera",
                    "Capture region",
                    false,
                    cx,
                    Command::Action(Action::Screenshot),
                ))
                .child(self.icon_button(
                    "ellipsis",
                    "More tools",
                    false,
                    cx,
                    Command::TogglePanel(Panel::Menu),
                ));
        }
        row
    }
    pub(in crate::app) fn panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let app = self.app.read(cx);
        let panel = app.toolbar_state.panel.unwrap_or(Panel::Status);
        let tool = app.editor.tool();
        let fade = app.editor.style().fade;
        let size = app.editor.style().size(tool);
        let color = app.editor.style().color;
        let background = app.preferences.background;
        let halo = app.preferences.cursor_halo;
        let status = if app.capture.selecting() {
            "Drag a region on a display. Escape cancels.".to_owned()
        } else {
            app.status.clone()
        };
        let mut root = div()
            .id("panel")
            .tab_group()
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    view.dispatch(cx, Command::Dismiss);
                    cx.stop_propagation();
                } else if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .w_full()
            .min_h_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .text_color(rgb(0xf2f5f7));
        match panel {
            Panel::Shape => {
                let mut row = div().flex().flex_wrap().flex_shrink_0().gap_1();
                for t in [
                    Tool::Line,
                    Tool::Arrow,
                    Tool::Rectangle,
                    Tool::Ellipse,
                    Tool::Text,
                ] {
                    row = row.child(self.button(
                        t.label(),
                        tool == t,
                        cx,
                        Command::Action(Action::Tool(t)),
                    ));
                }
                root = root.child(row);
            }
            Panel::Fade => {
                root = root.child("Fade timing");
                let mut row = div().flex().flex_wrap().flex_shrink_0().gap_1();
                for value in Fade::ALL {
                    row = row.child(self.button(
                        value.label(),
                        fade == value,
                        cx,
                        Command::Edit(Edit::Fade(value)),
                    ));
                }
                root = root.child(row);
            }
            Panel::Size => {
                root = root.child("Stroke size");
                let mut row = div().flex().flex_wrap().flex_shrink_0().gap_1();
                for value in Size::ALL {
                    row = row.child(self.button(
                        ["Smallest", "Small", "Medium", "Large", "Largest"][value.index()],
                        size == value,
                        cx,
                        Command::Edit(Edit::Size(value)),
                    ));
                }
                root = root.child(row);
            }
            Panel::Color => {
                root = root.child("Ink color");
                for colors in COLORS.chunks(8) {
                    let mut row = div().flex().flex_shrink_0().gap_1();
                    for &value in colors {
                        let [r, g, b] = value;
                        row = row.child(
                            div()
                                .id(format!("color-{r}-{g}-{b}"))
                                .role(gpui::Role::Button)
                                .aria_label(format!("#{r:02X}{g:02X}{b:02X}"))
                                .aria_selected(value == color)
                                .tab_index(0)
                                .size(px(26.))
                                .rounded_full()
                                .bg(rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32))
                                .border_2()
                                .border_color(if value == color {
                                    rgb(0x46d9cb)
                                } else {
                                    rgb(0x59616c)
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.dispatch(cx, Command::Color(value))
                                })),
                        );
                    }
                    root = root.child(row);
                }
                root = root.child(self.button("Custom color…", false, cx, Command::CustomColor));
            }
            Panel::CustomColor => {
                root = root.child(self.color_picker(window, cx));
            }
            Panel::Board => {
                root = root.child("Background");
                for (value, label) in [
                    (Background::Desktop, "Desktop"),
                    (Background::White, "Whiteboard"),
                    (Background::Black, "Blackboard"),
                ] {
                    root = root.child(self.button(
                        label,
                        background == value,
                        cx,
                        Command::Background(value),
                    ));
                }
            }
            Panel::Menu => {
                for label in [
                    "Show / hide marks",
                    "Fade timing…",
                    "Background…",
                    "Clear marks",
                    "Redo",
                    "Highlight cursor",
                    "Hide toolbar",
                ] {
                    root = root.child(self.button(
                        label,
                        label == "Highlight cursor" && halo,
                        cx,
                        match label {
                            "Show / hide marks" => Command::MenuAction(Action::Visibility),
                            "Fade timing…" => Command::OpenPanel(Panel::Fade),
                            "Background…" => Command::OpenPanel(Panel::Board),
                            "Clear marks" => Command::MenuAction(Action::Clear),
                            "Redo" => Command::MenuRedo,
                            "Highlight cursor" => Command::ToggleHalo,
                            _ => Command::MenuAction(Action::Ghost),
                        },
                    ));
                }
                root = root.child(
                    div()
                        .id("quit")
                        .px_2()
                        .py_1()
                        .cursor_pointer()
                        .child("Quit")
                        .on_click(|_, _, cx| cx.quit()),
                );
            }
            Panel::Status => {
                root =
                    root.child(status)
                        .child(self.button("Dismiss", false, cx, Command::Dismiss));
            }
        }
        div()
            .id("panel-scroll")
            .size_full()
            .overflow_y_scroll()
            .rounded_xl()
            .bg(rgb(0x20252b))
            .border_1()
            .border_color(rgb(0x3b444e))
            .child(root)
    }
}
struct TooltipText(&'static str);
impl Render for TooltipText {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_2()
            .rounded_md()
            .bg(rgb(0x20252b))
            .text_color(rgb(0xf2f5f7))
            .text_sm()
            .child(self.0)
    }
}
