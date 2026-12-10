use super::*;

const SHAPE_TOOLS: [Tool; 6] = [
    Tool::Rectangle,
    Tool::Diamond,
    Tool::Ellipse,
    Tool::Arrow,
    Tool::Line,
    Tool::AutoShape,
];
const TOOLBOX_TOOLS: [Tool; 9] = [
    Tool::Select,
    Tool::Lasso,
    Tool::Hand,
    Tool::Text,
    Tool::Image,
    Tool::Frame,
    Tool::Laser,
    Tool::StickyNote,
    Tool::BucketFill,
];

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
    Toolbox,
    Style,
    StartArrow,
    EndArrow,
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
            Self::Shape => (352., 152.),
            Self::Toolbox => (352., 208.),
            Self::Style => (352., 360.),
            Self::StartArrow | Self::EndArrow => (352., 400.),
            Self::Size | Self::Fade => (352., 88.),
            Self::Color => (272., 184.),
            Self::CustomColor => (272., 280.),
            Self::Board => (280., 176.),
            Self::Menu => (214., 304.),
            Self::Status => (310., 144.),
        };
        size(px(width), px(height))
    }
}
pub(in crate::app) struct State {
    pub panel: Option<Panel>,
    collapsed: bool,
    layer_origin: gpui::Point<Pixels>,
    shape: Tool,
    pub(in crate::app) picker: color_picker::Picker,
}
impl Default for State {
    fn default() -> Self {
        Self {
            panel: None,
            collapsed: false,
            layer_origin: point(px(24.), px(48.)),
            shape: Tool::Line,
            picker: color_picker::Picker::from_rgb([255, 0, 0]),
        }
    }
}
impl State {
    pub(in crate::app) fn size(&self) -> gpui::Size<Pixels> {
        size(px(if self.collapsed { 72. } else { 508. }), px(56.))
    }
    pub(in crate::app) fn layer_bounds(&self, extent: gpui::Size<Pixels>) -> Bounds<Pixels> {
        let bar = self.size();
        let origin = point(
            self.layer_origin
                .x
                .clamp(px(0.), (extent.width - bar.width).max(px(0.))),
            self.layer_origin
                .y
                .clamp(px(0.), (extent.height - bar.height).max(px(0.))),
        );
        Bounds::new(origin, bar)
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
        if SHAPE_TOOLS.contains(&tool) {
            self.shape = tool;
        }
        self.panel = None;
    }
    pub(in crate::app) fn toggle(&mut self, panel: Panel) {
        self.panel = (self.panel != Some(panel)).then_some(panel);
    }
}
impl View {
    fn focus_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "escape" {
            self.dispatch(cx, Command::Dismiss);
            cx.stop_propagation();
        } else if event.keystroke.key == "tab" {
            if event.keystroke.modifiers.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            cx.stop_propagation();
        }
    }
    pub(in crate::app) fn button(
        &self,
        label: impl Into<SharedString>,
        selected: bool,
        cx: &mut Context<Self>,
        command: Command,
    ) -> Stateful<Div> {
        let label = label.into();
        let icon = if let Command::Action(Action::Tool(tool)) = command {
            Some(icons::tool_icon(tool))
        } else {
            None
        };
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
            .flex()
            .items_center()
            .gap_2()
            .children(icon.map(|icon| {
                div()
                    .font_family("lucide")
                    .text_size(px(16.))
                    .child(icon.to_string())
            }))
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
            .on_click(cx.listener(move |view, event: &gpui::ClickEvent, _, cx| {
                let command = if event.modifiers().shift
                    && matches!(command, Command::Action(Action::Tool(Tool::Eraser)))
                {
                    Command::MenuAction(Action::Clear)
                } else {
                    command
                };
                view.dispatch(cx, command);
            }))
    }
    pub(super) fn layer_toolbar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bounds = self
            .app
            .read(cx)
            .toolbar_state
            .layer_bounds(window.viewport_size());
        div()
            .size_full()
            .relative()
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, window, cx| {
                let Some(grab) = view.toolbar_grab else {
                    return;
                };
                if !event.dragging() {
                    view.toolbar_grab = None;
                    return;
                }
                view.change(cx, |app| {
                    let state = &mut app.toolbar_state;
                    state.layer_origin = event.position - grab;
                    state.layer_origin = state.layer_bounds(window.viewport_size()).origin;
                });
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, _| view.toolbar_grab = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|view, _, _, _| view.toolbar_grab = None),
            )
            .child(
                div()
                    .absolute()
                    .left(bounds.origin.x)
                    .top(bounds.origin.y)
                    .child(self.toolbar(window, cx)),
            )
    }

    fn toolbar_grip(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("move-toolbar")
            .cursor_move()
            .w(px(14.))
            .when(cfg!(target_os = "windows"), |handle| {
                handle.window_control_area(gpui::WindowControlArea::Drag)
            })
            .child("⠿")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, window, cx| {
                    view.dispatch(cx, Command::ClosePanel);
                    if view.is_layer_toolbar(cx) {
                        let bounds = view
                            .app
                            .read(cx)
                            .toolbar_state
                            .layer_bounds(window.viewport_size());
                        view.toolbar_grab = Some(event.position - bounds.origin);
                    } else {
                        #[cfg(not(target_os = "windows"))]
                        window.start_window_move();
                    }
                }),
            )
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
            .on_key_down(cx.listener(Self::focus_key_down))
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
            .child(self.toolbar_grip(cx))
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
            for (icon, label, selected, command) in [
                (
                    "mouse-pointer-2",
                    "Pointer",
                    tool == Tool::Cursor,
                    Command::Action(Action::Tool(Tool::Cursor)),
                ),
                (
                    "pencil",
                    "Pen",
                    tool == Tool::Pen,
                    Command::Action(Action::Tool(Tool::Pen)),
                ),
                (
                    "highlighter",
                    "Highlighter",
                    tool == Tool::Highlighter,
                    Command::Action(Action::Tool(Tool::Highlighter)),
                ),
                (
                    "shapes",
                    "Shapes",
                    SHAPE_TOOLS.contains(&tool),
                    Command::ShapePanel(shape),
                ),
                (
                    "wrench",
                    "Toolbox",
                    TOOLBOX_TOOLS.contains(&tool),
                    Command::TogglePanel(Panel::Toolbox),
                ),
                (
                    "eraser",
                    "Eraser · Shift-click clears marks",
                    tool == Tool::Eraser,
                    Command::Action(Action::Tool(Tool::Eraser)),
                ),
                (
                    "circle-dot",
                    "Stroke size",
                    false,
                    Command::TogglePanel(Panel::Size),
                ),
            ] {
                row = row.child(self.icon_button(icon, label, selected, cx, command));
            }
            row = row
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
                );
            for (icon, label, command) in [
                (
                    "camera",
                    "Capture region",
                    Command::Action(Action::Screenshot),
                ),
                ("ellipsis", "More tools", Command::TogglePanel(Panel::Menu)),
            ] {
                row = row.child(self.icon_button(icon, label, false, cx, command));
            }
        }
        row
    }
    #[allow(
        clippy::too_many_lines,
        reason = "Keep the UI construction or protocol sequence together in execution order."
    )]
    #[allow(
        clippy::cognitive_complexity,
        clippy::float_cmp,
        reason = "Keep the drawing interaction state transitions together. Style values and cache identities require exact comparisons."
    )]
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
        let shape_style = app.editor.style().shape.clone();
        let selected_linear_style = app.editor.selected_linear_style().cloned();
        let has_arrows = tool == Tool::Arrow || app.editor.selection_has_arrows();
        let start_head = selected_linear_style
            .as_ref()
            .map_or(shape_style.start_head, |s| s.start_head);
        let end_head = selected_linear_style
            .as_ref()
            .map_or(shape_style.end_head, |s| s.end_head);
        let selected_roundness = app.editor.selected_roundness();
        let rounded = selected_roundness.unwrap_or(shape_style.rounded);
        let halo = app.preferences.cursor_halo;
        let status = if app.capture.selecting() {
            "Drag a region on a display. Escape cancels.".to_owned()
        } else {
            app.status.clone()
        };
        let mut root = div()
            .id("panel")
            .tab_group()
            .on_key_down(cx.listener(Self::focus_key_down))
            .w_full()
            .min_h_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .text_color(rgb(0xf2f5f7));
        match panel {
            Panel::Shape | Panel::Toolbox => {
                let mut row = div().flex().flex_wrap().flex_shrink_0().gap_1();
                let tools: &[Tool] = if panel == Panel::Shape {
                    &SHAPE_TOOLS
                } else {
                    &TOOLBOX_TOOLS
                };
                for &t in tools {
                    row = row.child(self.button(
                        t.label(),
                        tool == t,
                        cx,
                        Command::Action(Action::Tool(t)),
                    ));
                }
                root = root.child(row).child(self.button(
                    "Style…",
                    false,
                    cx,
                    Command::OpenPanel(Panel::Style),
                ));
            }
            Panel::Style => {
                let style = &shape_style;
                root = root.child("Stroke");
                let mut stroke_row = div().flex().gap_1();
                for (value, label) in [
                    (crate::model::StrokeStyle::Solid, "Solid"),
                    (crate::model::StrokeStyle::Dashed, "Dashed"),
                    (crate::model::StrokeStyle::Dotted, "Dotted"),
                ] {
                    stroke_row = stroke_row.child(self.button(
                        label,
                        style.stroke_style == value,
                        cx,
                        Command::Edit(Edit::StrokeStyle(value)),
                    ));
                }
                root = root.child(stroke_row).child("Roughness");
                let mut row = div().flex().gap_1();
                for (value, label) in [(0., "Architect"), (1., "Artist"), (2., "Cartoonist")] {
                    row = row.child(self.button(
                        label,
                        style.roughness == value,
                        cx,
                        Command::Edit(Edit::Roughness(value)),
                    ));
                }
                root = root.child(row);
                if matches!(
                    tool,
                    Tool::Line | Tool::Arrow | Tool::Rectangle | Tool::Diamond
                ) || selected_roundness.is_some()
                {
                    root = root.child("Path").child(
                        div()
                            .flex()
                            .gap_1()
                            .child(self.button(
                                "Sharp",
                                !rounded,
                                cx,
                                Command::Edit(Edit::Rounded(false)),
                            ))
                            .child(self.button(
                                "Round",
                                rounded,
                                cx,
                                Command::Edit(Edit::Rounded(true)),
                            )),
                    );
                    if has_arrows {
                        root = root.child(
                            div()
                                .flex()
                                .gap_1()
                                .child(self.button(
                                    "Start arrowhead…",
                                    false,
                                    cx,
                                    Command::OpenPanel(Panel::StartArrow),
                                ))
                                .child(self.button(
                                    "End arrowhead…",
                                    false,
                                    cx,
                                    Command::OpenPanel(Panel::EndArrow),
                                )),
                        );
                    }
                }
                root = root.child("Background");
                root = root.child(
                    div()
                        .flex()
                        .gap_1()
                        .child(self.button(
                            "Transparent",
                            style.fill.is_none(),
                            cx,
                            Command::Edit(Edit::Fill(None)),
                        ))
                        .child(self.button(
                            "Use ink color",
                            style.fill.is_some(),
                            cx,
                            Command::Edit(Edit::Fill(Some(color))),
                        )),
                );
                root = root.child("Fill");
                let mut row = div().flex().flex_wrap().gap_1();
                for (value, label) in [
                    (crate::model::FillStyle::Solid, "Solid"),
                    (crate::model::FillStyle::Hachure, "Hachure"),
                    (crate::model::FillStyle::CrossHatch, "Cross-hatch"),
                    (crate::model::FillStyle::Zigzag, "Zigzag"),
                ] {
                    row = row.child(self.button(
                        label,
                        style.fill_style == value,
                        cx,
                        Command::Edit(Edit::FillStyle(value)),
                    ));
                }
                root = root.child(row).child("Opacity");
                let mut row = div().flex().gap_1();
                for (value, label) in [(1., "100%"), (0.75, "75%"), (0.5, "50%"), (0.25, "25%")] {
                    row = row.child(self.button(
                        label,
                        style.opacity == value,
                        cx,
                        Command::Edit(Edit::Opacity(value)),
                    ));
                }
                root = root.child(row).child(self.button(
                    "Keep tool active",
                    style.locked,
                    cx,
                    Command::Edit(Edit::LockTool(!style.locked)),
                ));
            }
            Panel::StartArrow | Panel::EndArrow => {
                let start = panel == Panel::StartArrow;
                let selected = if start { start_head } else { end_head };
                root = root.child(if start {
                    "Start arrowhead"
                } else {
                    "End arrowhead"
                });
                let mut row = div().flex().flex_wrap().gap_1();
                for head in
                    std::iter::once(None).chain(crate::model::Arrowhead::ALL.into_iter().map(Some))
                {
                    row = row.child(self.button(
                        head.map_or("None", |head| head.label()),
                        selected == head,
                        cx,
                        Command::Edit(if start {
                            Edit::StartHead(head)
                        } else {
                            Edit::EndHead(head)
                        }),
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
                for (label, selected, command) in [
                    (
                        "Show / hide marks",
                        false,
                        Command::MenuAction(Action::Visibility),
                    ),
                    ("Fade timing…", false, Command::OpenPanel(Panel::Fade)),
                    ("Background…", false, Command::OpenPanel(Panel::Board)),
                    ("Redo", false, Command::MenuRedo),
                    ("Highlight cursor", halo, Command::ToggleHalo),
                    ("Hide toolbar", false, Command::MenuAction(Action::Ghost)),
                ] {
                    root = root.child(self.button(label, selected, cx, command));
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

#[cfg(test)]
mod tool_menu_tests {
    use super::*;
    #[test]
    fn toolbox_choices_do_not_replace_the_last_shape_and_menus_partition_tools() {
        let mut state = State::default();
        state.selected_tool(Tool::Rectangle);
        for tool in TOOLBOX_TOOLS {
            state.selected_tool(tool);
            assert_eq!(state.shape, Tool::Rectangle);
        }
        for tool in Tool::ALL {
            let occurrences = SHAPE_TOOLS
                .iter()
                .chain(&TOOLBOX_TOOLS)
                .filter(|t| **t == tool)
                .count();
            assert_eq!(
                occurrences,
                usize::from(!matches!(
                    tool,
                    Tool::Cursor | Tool::Pen | Tool::Highlighter | Tool::Eraser
                )),
                "{tool:?}"
            );
        }
    }
}
