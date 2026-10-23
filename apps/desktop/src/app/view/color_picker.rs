use super::*;
use palette::{FromColor, Hsv, Srgb};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
pub(in crate::app) struct Picker {
    hue: f32,
    saturation: f32,
    value: f32,
}
impl Picker {
    pub(in crate::app) fn nudge(self, dx: f32, dy: f32, hue: bool) -> Self {
        self.color_at(
            if hue {
                self.hue
            } else {
                self.saturation
            } + dx,
            1.0 - self.value + dy,
            hue,
        )
    }

    pub(in crate::app) fn from_rgb([r, g, b]: [u8; 3]) -> Self {
        let hsv = Hsv::from_color(Srgb::new(r, g, b).into_format::<f32>());
        Self {
            hue: hsv.hue.into_positive_degrees() / 360.0,
            saturation: hsv.saturation,
            value: hsv.value,
        }
    }
    pub(in crate::app) fn rgb(self) -> [u8; 3] {
        let rgb: Srgb<u8> = Srgb::from_color(Hsv::new(
            self.hue * 360.0,
            self.saturation,
            self.value,
        ))
        .into_format();
        [rgb.red, rgb.green, rgb.blue]
    }
    pub(in crate::app) fn color_at(self, x: f32, y: f32, hue: bool) -> Self {
        if hue {
            Self {
                hue: x.clamp(0.0, 1.0),
                ..self
            }
        } else {
            Self {
                saturation: x.clamp(0.0, 1.0),
                value: 1.0 - y.clamp(0.0, 1.0),
                ..self
            }
        }
    }
}
fn color([r, g, b]: [u8; 3]) -> gpui::Rgba {
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}
impl View {
    #[allow(
        clippy::too_many_lines,
        reason = "Keep the UI construction or protocol sequence together in execution order."
    )]
    fn color_surface(
        &self,
        hue: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let picker = self.app.read(cx).toolbar_state.picker;
        let bounds = Rc::new(Cell::new(None::<Bounds<Pixels>>));
        let click_bounds = bounds.clone();
        let move_bounds = bounds.clone();
        div()
            .id(if hue {
                "color-hue"
            } else {
                "color-shade"
            })
            .aria_label(if hue {
                "Hue, use left and right arrows"
            } else {
                "Shade, use arrow keys"
            })
            .tab_index(0)
            .focus(|s| s.border_color(rgb(0x46d9cb)))
            .w_full()
            .h(px(if hue {
                20.0
            } else {
                144.0
            }))
            .flex_shrink_0()
            .border_1()
            .border_color(rgb(0x59616c))
            .cursor_crosshair()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                    if let Some(bounds) = click_bounds.get() {
                        view.pick_color(event.position, bounds, hue, cx);
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_move(cx.listener(
                move |view, event: &MouseMoveEvent, _, cx| {
                    if event.pressed_button == Some(MouseButton::Left)
                        && let Some(bounds) = move_bounds.get()
                    {
                        view.pick_color(event.position, bounds, hue, cx);
                    }
                },
            ))
            .on_key_down(cx.listener(
                move |view, event: &KeyDownEvent, _, cx| {
                    let (dx, dy) = match event.keystroke.key.as_str() {
                        "left" => (-0.01, 0.0),
                        "right" => (0.01, 0.0),
                        "up" if !hue => (0.0, -0.01),
                        "down" if !hue => (0.0, 0.01),
                        _ => return,
                    };
                    view.dispatch(
                        cx,
                        Command::NudgeColor {
                            dx,
                            dy,
                            hue,
                        },
                    );
                    cx.stop_propagation();
                },
            ))
            .child(
                canvas(
                    move |area, _, _| {
                        bounds.set(Some(area));
                    },
                    move |area, _, window, _| {
                        let rows: u16 = if hue {
                            1
                        } else {
                            144
                        };
                        let columns: u16 = if hue {
                            6
                        } else {
                            1
                        };
                        for row in 0..rows {
                            for column in 0..columns {
                                let (left, right, angle) = if hue {
                                    let p = Picker {
                                        saturation: 1.0,
                                        value: 1.0,
                                        ..picker
                                    };
                                    (
                                        p.color_at(
                                            f32::from(column) / 6.0,
                                            0.0,
                                            true,
                                        )
                                        .rgb(),
                                        p.color_at(
                                            f32::from(column + 1) / 6.0,
                                            0.0,
                                            true,
                                        )
                                        .rgb(),
                                        90.0,
                                    )
                                } else {
                                    let y =
                                        f32::from(row) / f32::from(rows - 1);
                                    (
                                        picker.color_at(0.0, y, false).rgb(),
                                        picker.color_at(1.0, y, false).rgb(),
                                        90.0,
                                    )
                                };
                                let quad = Bounds::new(
                                    area.origin
                                        + point(
                                            area.size.width
                                                * (f32::from(column)
                                                    / f32::from(columns)),
                                            area.size.height
                                                * (f32::from(row)
                                                    / f32::from(rows)),
                                        ),
                                    size(
                                        area.size.width / f32::from(columns),
                                        area.size.height / f32::from(rows),
                                    ),
                                );
                                window.paint_quad(
                                    PaintQuad::new(quad).background(
                                        gpui::linear_gradient(
                                            angle,
                                            gpui::linear_color_stop(
                                                color(left),
                                                0.0,
                                            ),
                                            gpui::linear_color_stop(
                                                color(right),
                                                1.0,
                                            ),
                                        )
                                        .color_space(gpui::ColorSpace::Srgb),
                                    ),
                                );
                            }
                        }
                        let x = if hue {
                            picker.hue
                        } else {
                            picker.saturation
                        };
                        let y = if hue {
                            0.5
                        } else {
                            1.0 - picker.value
                        };
                        let marker = Bounds::new(
                            area.origin
                                + point(
                                    (area.size.width - px(8.0)) * x,
                                    (area.size.height - px(8.0)) * y,
                                ),
                            size(px(8.0), px(8.0)),
                        );
                        let mut outline = PaintQuad::new(marker);
                        outline.border_widths = px(1.0).into();
                        outline.border_color = rgb(0xffffff).into();
                        window.paint_quad(outline);
                    },
                )
                .size_full(),
            )
    }
    fn pick_color(
        &self,
        position: gpui::Point<Pixels>,
        bounds: Bounds<Pixels>,
        hue: bool,
        cx: &mut Context<Self>,
    ) {
        let x = f32::from(position.x - bounds.origin.x)
            / f32::from(bounds.size.width);
        let y = f32::from(position.y - bounds.origin.y)
            / f32::from(bounds.size.height);
        self.dispatch(
            cx,
            Command::PickColor {
                x,
                y,
                hue,
            },
        );
    }
    pub(in crate::app) fn color_picker(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let [r, g, b] = self.app.read(cx).editor.style().color;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.color_surface(false, cx))
            .child(self.color_surface(true, cx))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div().size(px(20.0)).rounded_md().bg(color([r, g, b])),
                    )
                    .child(format!("#{r:02X}{g:02X}{b:02X}")),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(self.button(
                        "Swatches",
                        false,
                        cx,
                        Command::OpenPanel(toolbar::Panel::Color),
                    ))
                    .child(self.button("Done", false, cx, Command::ClosePanel)),
            )
    }
}
