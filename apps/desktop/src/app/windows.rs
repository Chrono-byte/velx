use super::{App, Surface, View, toolbar};
use crate::platform::{
    Desktop, Display, Placement, Stacking, Tasklist, WindowPolicy, WindowRole, Workspace,
};
use epic_pen_rs::model::Tool;
#[cfg(target_os = "linux")]
use gpui::LinuxWindowBackground;
#[cfg(target_os = "windows")]
use gpui::WindowsWindowBackground;
use gpui::{
    AppContext, Bounds, Entity, Pixels, WindowBounds, WindowHandle, WindowKind, WindowOptions,
    point, px, size,
};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) struct Windows {
    toolbar: WindowHandle<View>,
    toolbar_token: String,
    panel_window: Option<(Display, WindowHandle<View>)>,
    requested_panel: Option<toolbar::Panel>,
    overlays: HashMap<String, (Display, WindowHandle<View>)>,
    layer_toolbar_display: Option<Display>,
}
impl Windows {
    pub fn new(cx: &mut gpui::App, app: &Entity<App>) -> Self {
        let toolbar = open_toolbar(cx, app);
        let toolbar_token = toolbar.1.clone();
        let toolbar = toolbar.0;
        let panel_window: Option<(Display, WindowHandle<View>)> = if app
            .read(cx)
            .desktop
            .as_ref()
            .is_some_and(Desktop::is_wayland)
        {
            let display = {
                let displays = &app.read(cx).displays;
                displays
                    .iter()
                    .find(|display| display.primary)
                    .or_else(|| displays.first())
                    .cloned()
            };
            display.map(|display| {
                let screen = display.logical_bounds(true);
                let (handle, _) = open_surface(
                    cx,
                    app,
                    Surface::Panel(display.key.clone()),
                    window_token(),
                    screen,
                    WindowPolicySpec {
                        role: WindowRole::Panel,
                        placement: Placement::ToolbarAdjacent,
                        monitor: Some(display.id),
                        anchor: Some(toolbar_token.clone()),
                        offset_y: Some(display.id as i32),
                    },
                );
                (display, handle)
            })
        } else {
            None
        };
        Self {
            toolbar,
            toolbar_token,
            panel_window,
            requested_panel: None,
            overlays: HashMap::new(),
            layer_toolbar_display: layer_toolbar_display(app.read(cx)),
        }
    }
    pub fn reconcile(&mut self, cx: &mut gpui::App, app: &Entity<App>) {
        let displays = app.read(cx).displays.clone();
        let layer_display = layer_toolbar_display(app.read(cx));
        if layer_display != self.layer_toolbar_display {
            self.layer_toolbar_display = layer_display;
            let (toolbar, token) = open_toolbar(cx, app);
            let old = std::mem::replace(&mut self.toolbar, toolbar);
            self.toolbar_token = token;
            let _ = old.update(cx, |_, window, _| window.remove_window());
            if let Some((_, panel)) = self.panel_window.take() {
                let _ = panel.update(cx, |_, window, _| window.remove_window());
            }
        }
        let disconnected_wayland = app
            .read(cx)
            .desktop
            .as_ref()
            .is_some_and(|desktop| desktop.is_wayland() && !desktop.healthy());
        if disconnected_wayland {
            for (_, (_, handle)) in self.overlays.drain() {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
            if let Some((_, handle)) = self.panel_window.take() {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        }
        for display in &displays {
            if disconnected_wayland {
                break;
            }
            // GPUI's minimum size is an open-time option. Recreate
            // changed surfaces so a smaller monitor is not limited
            // by its previous dimensions; engine boards stay keyed
            // by the stable display identity.
            if self
                .overlays
                .get(&display.key)
                .is_some_and(|(old, _)| old != display)
                && let Some((_, handle)) = self.overlays.remove(&display.key)
            {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
            if !self.overlays.contains_key(&display.key) {
                let bounds = Bounds::new(
                    point(
                        px(display.x as f32 / display.scale),
                        px(display.y as f32 / display.scale),
                    ),
                    size(
                        px(display.width as f32 / display.scale),
                        px(display.height as f32 / display.scale),
                    ),
                );
                let (handle, _) = open_surface(
                    cx,
                    app,
                    Surface::Ink(display.key.clone()),
                    window_token(),
                    bounds,
                    WindowPolicySpec {
                        role: WindowRole::MonitorOverlay,
                        placement: Placement::MonitorBounds,
                        monitor: Some(display.id),
                        anchor: None,
                        offset_y: None,
                    },
                );
                self.overlays
                    .insert(display.key.clone(), (display.clone(), handle));
            }
        }
        self.overlays.retain(|key, (_, handle)| {
            if displays.iter().any(|d| &d.key == key) {
                true
            } else {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
                false
            }
        });
        let show_panel = app
            .read(cx)
            .toolbar_state
            .panel
            .filter(|_| !app.read(cx).hidden());
        if show_panel != self.requested_panel {
            self.requested_panel = show_panel;
            app.update(cx, |app, _| {
                app.popout = None;
            });
        }
        let placement = self
            .toolbar
            .update(cx, |_, window, cx| {
                let (toolbar_bounds, wayland, bar_width) = {
                    let state = app.read(cx);
                    let desktop = state.desktop.as_ref()?;
                    (
                        desktop.toolbar_bounds(window),
                        desktop.is_wayland(),
                        state.toolbar_state.size().width,
                    )
                };
                let Some(toolbar_bounds) = toolbar_bounds else {
                    app.update(cx, |app, _| {
                        if let Some(desktop) = &mut app.desktop {
                            desktop.refresh_toolbar();
                        }
                    });
                    return None;
                };
                show_panel?;
                let bar_bounds = Bounds::new(
                    toolbar_bounds.origin,
                    size(
                        toolbar_bounds.size.width.min(bar_width),
                        toolbar_bounds.size.height,
                    ),
                );
                #[cfg(target_os = "windows")]
                let (display, local_bar) = crate::platform::windows_panel_placement(
                    &displays,
                    bar_bounds,
                    window.scale_factor(),
                )?;
                #[cfg(not(target_os = "windows"))]
                let display = displays
                    .iter()
                    .find(|d| {
                        if app
                            .read(cx)
                            .desktop
                            .as_ref()
                            .is_some_and(Desktop::is_layer_shell)
                        {
                            d.primary
                        } else {
                            d.logical_bounds(wayland).contains(&bar_bounds.center())
                        }
                    })
                    .or_else(|| displays.iter().find(|d| d.primary))
                    .or_else(|| displays.first())?
                    .clone();
                let screen = display.logical_bounds(wayland);
                #[cfg(not(target_os = "windows"))]
                let local_bar = Bounds::new(bar_bounds.origin - screen.origin, bar_bounds.size);
                Some((display, local_bar, screen))
            })
            .ok()
            .flatten();
        if let Some((display, bounds, screen)) = placement {
            let wayland = app
                .read(cx)
                .desktop
                .as_ref()
                .is_some_and(|d| d.is_wayland());
            app.update(cx, |app, _| {
                app.popout = Some((display.key.clone(), bounds))
            });
            if self
                .panel_window
                .as_ref()
                .is_some_and(|(old, _)| old != &display)
                && let Some((_, handle)) = self.panel_window.take()
            {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
            if self.panel_window.is_none() {
                let (handle, _) = open_surface(
                    cx,
                    app,
                    Surface::Panel(display.key.clone()),
                    window_token(),
                    screen,
                    WindowPolicySpec {
                        role: WindowRole::Panel,
                        placement: Placement::ToolbarAdjacent,
                        monitor: Some(display.id),
                        anchor: Some(self.toolbar_token.clone()),
                        offset_y: Some(display.id as i32),
                    },
                );
                self.panel_window = Some((display.clone(), handle));
            }
            if !wayland && let Some((_, handle)) = &self.panel_window {
                let _ = handle.update(cx, |_, window, _| {
                    #[cfg(target_os = "windows")]
                    crate::platform::place_overlay(window, &display);
                    #[cfg(not(target_os = "windows"))]
                    {
                        if window.viewport_size() != screen.size {
                            window.resize(screen.size);
                        }
                        crate::platform::move_panel(window, screen.origin);
                    }
                });
            }
        }
        let _ = self.toolbar.update(cx, |_, window, cx| {
            app.update(cx, |app, _| {
                if let Some(desktop) = &mut app.desktop {
                    let surfaces = app.displays.clone();
                    desktop.maintain(window, &surfaces);
                }
            });
        });
    }
}

fn open_surface(
    cx: &mut gpui::App,
    app: &Entity<App>,
    surface: Surface,
    token: String,
    bounds: Bounds<Pixels>,
    spec: WindowPolicySpec,
) -> (WindowHandle<View>, String) {
    let app = app.clone();
    let policy = WindowPolicy {
        token: token.clone(),
        role: spec.role,
        placement: spec.placement,
        monitor: spec.monitor,
        anchor: spec.anchor,
        offset_y: spec.offset_y,
        stacking: Stacking::Above,
        workspace: Workspace::All,
        tasklist: Tasklist::Hidden,
    };
    #[cfg(target_os = "linux")]
    app.update(cx, |app, _| {
        if let Some(desktop) = &mut app.desktop {
            desktop.register_window(policy);
        }
    });
    #[cfg(target_os = "windows")]
    let _ = policy;
    let toolbar = matches!(surface, Surface::Toolbar);
    #[cfg(target_os = "linux")]
    let layer_shell = app
        .read(cx)
        .desktop
        .as_ref()
        .is_some_and(Desktop::is_layer_shell);
    // Opposite anchors with zero requested dimensions let the compositor supply
    // the true logical extent, including fractional scaling and rotated outputs.
    #[cfg(target_os = "linux")]
    let bounds = if layer_shell && !toolbar {
        Bounds::new(bounds.origin, size(px(0.), px(0.)))
    } else {
        bounds
    };
    #[cfg(target_os = "linux")]
    let display_id = layer_shell
        .then(|| {
            let state = app.read(cx);
            let display = spec
                .monitor
                .and_then(|id| state.displays.iter().find(|d| d.id == id))
                .or_else(|| state.displays.iter().find(|d| d.primary));
            display.map(|d| gpui::DisplayId::new(d.id as u64))
        })
        .flatten();
    #[cfg(target_os = "windows")]
    let overlay_display = match &surface {
        Surface::Ink(key) | Surface::Panel(key) => app
            .read(cx)
            .displays
            .iter()
            .find(|d| &d.key == key)
            .cloned(),
        _ => None,
    };
    #[cfg(target_os = "windows")]
    let display_id = overlay_display.as_ref().and_then(|display| {
        cx.displays()
            .into_iter()
            .find(|candidate| candidate.bounds() == display.logical_bounds(false))
            .map(|candidate| candidate.id())
    });
    let window_token = token.clone();
    let handle = cx
        .open_window(
            WindowOptions {
                display_id,
                window_min_size: matches!(surface, Surface::Ink(_) | Surface::Panel(_))
                    .then_some(bounds.size)
                    .filter(|size| size.width > px(0.) && size.height > px(0.)),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_decorations: matches!(surface, Surface::Panel(_))
                    .then_some(gpui::WindowDecorations::Client),
                focus: false,
                inactive_frame_interval: None,
                #[cfg(target_os = "linux")]
                kind: if layer_shell {
                    layer_window_kind(&surface)
                } else if matches!(surface, Surface::Panel(_)) {
                    if app
                        .read(cx)
                        .desktop
                        .as_ref()
                        .is_some_and(|d| d.is_wayland())
                    {
                        WindowKind::Floating
                    } else {
                        WindowKind::PopUp
                    }
                } else {
                    WindowKind::Normal
                },
                #[cfg(target_os = "windows")]
                kind: WindowKind::PopUp,
                is_resizable: false,
                is_minimizable: false,
                app_id: Some("org.epicpen.EpicPen".into()),
                #[cfg(target_os = "linux")]
                linux_window_background: LinuxWindowBackground::Transparent,
                #[cfg(target_os = "windows")]
                windows_window_background: WindowsWindowBackground::Transparent,
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title(&window_token);
                crate::platform::prepare_window(window);
                #[cfg(target_os = "windows")]
                if let Some(display) = &overlay_display {
                    crate::platform::place_overlay(window, display);
                }
                let closing = app.clone();
                window.on_window_should_close(cx, move |_, cx| {
                    closing.update(cx, |app, _| {
                        app.finish_input(true);
                        app.choose_tool(Tool::Cursor);
                        app.ctx.request_repaint();
                    });
                    if toolbar {
                        cx.quit();
                    }
                    false
                });
                cx.new(|cx| View::new(app, surface, window, cx))
            },
        )
        .expect("create application window");
    (handle, token)
}

fn layer_toolbar_display(app: &App) -> Option<Display> {
    app.desktop.as_ref().filter(|d| d.is_layer_shell())?;
    app.displays.iter().find(|d| d.primary).cloned()
}

fn open_toolbar(cx: &mut gpui::App, app: &Entity<App>) -> (WindowHandle<View>, String) {
    open_surface(
        cx,
        app,
        Surface::Toolbar,
        window_token(),
        Bounds::new(point(px(24.), px(48.)), size(px(472.), px(56.))),
        WindowPolicySpec {
            role: WindowRole::Toolbar,
            placement: Placement::PrimaryToolbar,
            monitor: None,
            anchor: None,
            offset_y: None,
        },
    )
}

#[cfg(target_os = "linux")]
fn layer_window_kind(surface: &Surface) -> WindowKind {
    use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
    let toolbar = matches!(surface, Surface::Toolbar);
    WindowKind::LayerShell(LayerShellOptions {
        namespace: "org.epicpen.EpicPen".into(),
        // Keep the controls above the ink even if the compositor maps ink last.
        layer: if matches!(surface, Surface::Ink(_)) {
            Layer::Top
        } else {
            Layer::Overlay
        },
        anchor: if toolbar {
            Anchor::TOP | Anchor::LEFT
        } else {
            Anchor::all()
        },
        exclusive_zone: Some(px(-1.)),
        margin: toolbar.then_some((px(48.), px(0.), px(0.), px(24.))),
        keyboard_interactivity: KeyboardInteractivity::OnDemand,
        ..Default::default()
    })
}

struct WindowPolicySpec {
    role: WindowRole,
    placement: Placement,
    monitor: Option<u32>,
    anchor: Option<String>,
    offset_y: Option<i32>,
}

fn window_token() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    format!(
        "epw-{:032x}",
        time ^ ((std::process::id() as u128) << 64) ^ sequence as u128
    )
}
