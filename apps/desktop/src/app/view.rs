pub(super) mod color_picker;
pub(super) mod icons;
mod ink;
mod input_region;
mod media;
mod panel;
mod text;
mod text_input;
pub(super) mod toolbar;
use super::{App, Command};
use crate::{
    editor::{Edit, Phase},
    model::{Background, Fade, Point, Size, Tool},
};
use crate::{hotkeys::Action, render};
use gpui::{
    AppContext, Bounds, Context, Div, Entity, EntityId, FocusHandle, Focusable, KeyDownEvent,
    KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render,
    ScrollEvent, SharedString, Stateful, Subscription, TextRun, Window, canvas, div, fill, font,
    point, prelude::*, px, rgb, rgba, size,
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
    toolbar_grab: Option<gpui::Point<Pixels>>,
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
            toolbar_grab: None,
            text_subscription: None,
            input_regions: Default::default(),
            #[cfg(target_os = "windows")]
            visible: true,
        }
    }
    fn is_layer_toolbar(&self, cx: &gpui::App) -> bool {
        matches!(self.surface, Surface::Toolbar)
            && self
                .app
                .read(cx)
                .desktop
                .as_ref()
                .is_some_and(crate::platform::Desktop::is_layer_shell)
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
        let layer_toolbar = self.is_layer_toolbar(cx);
        if !matches!(self.surface, Surface::Panel(_)) || transparent {
            let regions = if passthrough {
                Vec::new()
            } else {
                let viewport = window.viewport_size();
                let toolbar = &self.app.read(cx).toolbar_state;
                let bounds = if layer_toolbar {
                    toolbar.layer_bounds(viewport)
                } else {
                    let extent = if matches!(self.surface, Surface::Toolbar) {
                        toolbar.size()
                    } else {
                        viewport
                    };
                    Bounds::new(point(px(0.), px(0.)), extent)
                };
                vec![bounds]
            };
            if self
                .input_regions
                .borrow_mut()
                .update(&regions, window.scale_factor())
            {
                crate::platform::input_region(window, &regions);
            }
        }
        // ShowWindowAsync queues a native request. Send one when visibility changes.
        #[cfg(target_os = "windows")]
        {
            let visible = !transparent;
            if self.visible != visible {
                crate::platform::set_visible(window, visible);
                self.visible = visible;
            }
        }
        if transparent {
            self.toolbar_grab = None;
            return div().size_full().into_any_element();
        }
        match self.surface.clone() {
            Surface::Toolbar if layer_toolbar => self.layer_toolbar(window, cx).into_any_element(),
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
