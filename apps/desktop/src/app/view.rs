pub(super) mod color_picker;
pub(super) mod icons;
mod ink;
mod input_region;
mod media;
mod panel;
mod text;
pub(super) mod toolbar;
use super::{App, Command};
use crate::{
    editor::{Edit, Phase},
    model::{Background, Fade, Point, Size, Tool},
};
use crate::{hotkeys::Action, render};
use gpui::{
    AppContext, BorderStyle, Bounds, Context, Div, Entity, EntityId, FocusHandle, Focusable,
    KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad,
    Pixels, Render, ScrollWheelEvent, SharedString, Stateful, Subscription, TextRun, Window,
    canvas, div, font, point, prelude::*, px, rgb, rgba, size,
};

#[derive(Clone)]
pub enum Surface {
    Toolbar,
    Panel(String),
    Ink(String),
}
pub struct View {
    app: Entity<App>,
    render_cache: std::rc::Rc<std::cell::RefCell<render::RenderCache>>,
    surface: Surface,
    focus: FocusHandle,
    _subscription: Subscription,
    _activation: Subscription,
    _bounds: Subscription,
    text_subscription: Option<(EntityId, Subscription)>,
    input_regions: std::rc::Rc<std::cell::RefCell<input_region::InputRegionCache>>,
    #[cfg(target_os = "windows")]
    visible: bool,
}
impl View {
    pub fn new(
        app: Entity<App>,
        surface: Surface,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        let mut previous_bounds = (window.bounds(), window.scale_factor());
        let bounds = cx.observe_window_bounds(window, move |view, window, cx| {
            let next = (window.bounds(), window.scale_factor());
            if previous_bounds != next {
                previous_bounds = next;
                view.app.read(cx).ctx.request_repaint();
            }
        });
        let activation = cx.observe_window_activation(window, |view, window, cx| {
            if !window.is_window_active() && matches!(view.surface, Surface::Ink(_)) {
                view.change(cx, |app| {
                    app.editor.pan_modifier(false);
                    if app.editor.has_drafts() {
                        app.finish_input(true);
                    }
                });
            }
        });
        Self {
            app,
            render_cache: Default::default(),
            surface,
            focus: cx.focus_handle(),
            _subscription: subscription,
            _activation: activation,
            _bounds: bounds,
            text_subscription: None,
            input_regions: Default::default(),
            #[cfg(target_os = "windows")]
            visible: true,
        }
    }
    fn dispatch(&self, cx: &mut Context<Self>, command: Command) {
        if matches!(command, Command::Action(Action::Tool(Tool::Image))) {
            self.import_image(cx);
        } else {
            self.change(cx, |app| app.dispatch(command));
        }
    }
    fn change(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut App)) {
        self.app.update(cx, |app, cx| {
            f(app);
            app.ctx.request_repaint();
            cx.notify();
        });
    }
}
impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (hide, passthrough, healthy, panel) = {
            let app = self.app.read(cx);
            (
                app.hidden(),
                app.passthrough(),
                app.desktop
                    .as_ref()
                    .is_none_or(super::super::platform::Desktop::healthy),
                app.toolbar_state.panel,
            )
        };
        let transparent = match &self.surface {
            Surface::Toolbar => hide,
            Surface::Panel(key) => {
                hide || !healthy
                    || panel.is_none()
                    || self
                        .app
                        .read(cx)
                        .popout
                        .as_ref()
                        .is_none_or(|(k, _)| k != key)
            }
            Surface::Ink(key) => {
                !healthy || !self.app.read(cx).displays.iter().any(|d| &d.key == key)
            }
        };
        let passthrough = transparent || matches!(self.surface, Surface::Ink(_)) && passthrough;
        if !matches!(self.surface, Surface::Panel(_)) || transparent {
            let regions = if passthrough {
                Vec::new()
            } else {
                let extent = if matches!(self.surface, Surface::Toolbar) {
                    self.app.read(cx).toolbar_state.size()
                } else {
                    window.viewport_size()
                };
                vec![Bounds::new(point(px(0.), px(0.)), extent)]
            };
            if self
                .input_regions
                .borrow_mut()
                .update(&regions, window.scale_factor())
            {
                crate::platform::input_region(window, &regions);
            }
        }
        // GPUI's Windows backend schedules a native show operation for every call.
        // Hidden popouts need no transparent full-monitor surface at all.
        #[cfg(target_os = "windows")]
        {
            let visible = !transparent;
            if self.visible != visible {
                window.set_visible(visible);
                self.visible = visible;
            }
        }
        #[cfg(not(target_os = "windows"))]
        window.set_visible(true);
        if transparent {
            return div().size_full().into_any_element();
        }
        match self.surface.clone() {
            Surface::Toolbar => {
                let desired = self.app.read(cx).toolbar_state.frame_size();
                if window.viewport_size() != desired {
                    window.resize(desired);
                }
                self.toolbar(window, cx).into_any_element()
            }
            Surface::Panel(_) => match panel {
                Some(panel) => self.panel_surface(panel, window, cx),
                None => div().into_any_element(),
            },

            Surface::Ink(key) => self.ink(key, window, cx),
        }
    }
}
