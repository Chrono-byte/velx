use super::{App, Surface, View, toolbar};
use crate::model::Tool;
use crate::platform::{Desktop, Display, WindowPolicy};
use gpui::{
    AppContext, AsyncApp, Bounds, Entity, Pixels, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, point, px, size,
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
    pub async fn new(cx: &mut AsyncApp, app: &Entity<App>) -> Self {
        let (toolbar, toolbar_token) = open_toolbar(cx, app).await;
        let (panel_display, layer_toolbar_display) = app.read_with(cx, |app, _| {
            let panel_display = app
                .desktop
                .as_ref()
                .filter(|desktop| desktop.is_wayland())
                .and_then(|_| {
                    app.displays
                        .iter()
                        .find(|display| display.primary)
                        .or_else(|| app.displays.first())
                })
                .cloned();
            (panel_display, layer_toolbar_display(app))
        });
        let panel_window = if let Some(display) = panel_display {
            let screen = display.logical_bounds(true);
            let handle = open_panel(cx, app, &display, &toolbar_token, screen).await;
            Some((display, handle))
        } else {
            None
        };
        Self {
            toolbar,
            toolbar_token,
            panel_window,
            requested_panel: None,
            overlays: HashMap::new(),
            layer_toolbar_display,
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "Keep the UI construction or protocol sequence together in execution order."
    )]
    pub async fn reconcile(&mut self, cx: &mut AsyncApp, app: &Entity<App>) {
        let (displays, layer_display) = app.read_with(cx, |app, _| {
            (app.displays.clone(), layer_toolbar_display(app))
        });
        if layer_display != self.layer_toolbar_display {
            self.layer_toolbar_display = layer_display;
            let (toolbar, token) = open_toolbar(cx, app).await;
            let old = std::mem::replace(&mut self.toolbar, toolbar);
            self.toolbar_token = token;
            let _ = old.update(cx, |_, window, _| window.remove_window());
            if let Some((_, panel)) = self.panel_window.take() {
                let _ = panel.update(cx, |_, window, _| window.remove_window());
            }
        }
        let disconnected_wayland = app.read_with(cx, |app, _| {
            app.desktop
                .as_ref()
                .is_some_and(|desktop| desktop.is_wayland() && !desktop.healthy())
        });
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
                let bounds = display.logical_bounds(false);
                let (handle, _) = open_surface(
                    cx,
                    app,
                    Surface::Ink(display.key.clone()),
                    bounds,
                    WindowPolicy::monitor_overlay(window_token(), display.id),
                )
                .await;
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
        let show_panel = app.read_with(cx, |app, _| {
            app.toolbar_state.panel.filter(|_| !app.hidden())
        });
        if show_panel != self.requested_panel {
            self.requested_panel = show_panel;
            app.update(cx, |app, _| {
                app.popout = None;
            });
        }
        #[cfg(target_os = "macos")]
        if show_panel.is_none()
            && let Some((_, handle)) = self.panel_window.take()
        {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
        let placement = self
            .toolbar
            .update(cx, |_, window, cx| {
                let (toolbar_bounds, wayland, bar_width) = {
                    let state = app.read(cx);
                    let desktop = state.desktop.as_ref()?;
                    let toolbar = if desktop.is_layer_shell() {
                        let display = displays.iter().find(|display| display.primary)?;
                        let local = state.toolbar_state.layer_bounds(window.viewport_size());
                        Some(Bounds::new(
                            display.logical_bounds(true).origin + local.origin,
                            local.size,
                        ))
                    } else {
                        desktop.toolbar_bounds(window)
                    };
                    (
                        toolbar,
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
        if let (Some((display, bounds, screen)), Some(panel)) = (placement, show_panel) {
            let wayland = app.read_with(cx, |app, _| {
                app.desktop.as_ref().is_some_and(Desktop::is_wayland)
            });
            app.update(cx, |app, _| {
                app.popout = Some((display.key.clone(), bounds))
            });
            #[cfg(target_os = "macos")]
            let panel_bounds = macos_panel_bounds(panel, bounds, screen);
            #[cfg(not(target_os = "macos"))]
            let panel_bounds = {
                let _ = panel;
                screen
            };
            if self
                .panel_window
                .as_ref()
                .is_some_and(|(old, _)| old != &display)
                && let Some((_, handle)) = self.panel_window.take()
            {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
            if self.panel_window.is_none() {
                let handle = open_panel(cx, app, &display, &self.toolbar_token, panel_bounds).await;
                self.panel_window = Some((display.clone(), handle));
            }
            if !wayland && let Some((_, handle)) = &self.panel_window {
                let _ = handle.update(cx, |_, window, _| {
                    #[cfg(target_os = "windows")]
                    crate::platform::place_overlay(window, &display);
                    #[cfg(target_os = "macos")]
                    crate::platform::macos::place_window(window, panel_bounds);
                    #[cfg(target_os = "linux")]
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

#[allow(
    clippy::expect_used,
    reason = "Failure to initialize this required application resource is fatal."
)]
async fn open_surface(
    cx: &mut AsyncApp,
    app: &Entity<App>,
    surface: Surface,
    bounds: Bounds<Pixels>,
    policy: WindowPolicy,
) -> (WindowHandle<View>, String) {
    let app = app.clone();
    let token = policy.token.clone();
    let request = cx.update(|cx| {
        #[cfg(target_os = "linux")]
        let monitor = policy.monitor;
        #[cfg(target_os = "linux")]
        app.update(cx, |app, _| {
            if let Some(desktop) = &mut app.desktop {
                desktop.register_window(policy);
            }
        });
        #[cfg(not(target_os = "linux"))]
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
        let bounds = if layer_shell {
            Bounds::new(bounds.origin, size(px(0.), px(0.)))
        } else {
            bounds
        };
        #[cfg(target_os = "linux")]
        let display_id = layer_shell
            .then(|| {
                let state = app.read(cx);
                let display = monitor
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
        #[cfg(target_os = "macos")]
        let display_id = match &surface {
            Surface::Ink(key) | Surface::Panel(key) => app
                .read(cx)
                .displays
                .iter()
                .find(|display| &display.key == key)
                .map(|display| gpui::DisplayId::new(u64::from(display.id))),
            Surface::Toolbar => None,
        };
        let window_token = token.clone();
        cx.open_window(
            WindowOptions {
                display_id,
                window_min_size: (matches!(surface, Surface::Ink(_))
                    || (!cfg!(target_os = "macos") && matches!(surface, Surface::Panel(_))))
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
                        .is_some_and(Desktop::is_wayland)
                    {
                        WindowKind::Floating
                    } else {
                        WindowKind::PopUp
                    }
                } else {
                    WindowKind::Normal
                },
                #[cfg(any(target_os = "windows", target_os = "macos"))]
                kind: WindowKind::PopUp,
                #[cfg(target_os = "macos")]
                show: false,
                #[cfg(target_os = "macos")]
                app_owns_titlebar_drag: true,
                is_resizable: false,
                is_minimizable: false,
                app_id: Some("org.epicpen.EpicPen".into()),
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title(&window_token);
                #[cfg(target_os = "macos")]
                crate::platform::macos::prepare_window(
                    window,
                    bounds,
                    matches!(surface, Surface::Ink(_)),
                );
                #[cfg(not(target_os = "macos"))]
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
    });
    (request.await.expect("create application window"), token)
}

fn layer_toolbar_display(app: &App) -> Option<Display> {
    app.desktop.as_ref().filter(|d| d.is_layer_shell())?;
    app.displays.iter().find(|d| d.primary).cloned()
}

async fn open_toolbar(cx: &mut AsyncApp, app: &Entity<App>) -> (WindowHandle<View>, String) {
    #[cfg(target_os = "macos")]
    let extent = app.read_with(cx, |app, _| app.toolbar_state.frame_size());
    #[cfg(not(target_os = "macos"))]
    let extent = size(px(472.), px(56.));
    open_surface(
        cx,
        app,
        Surface::Toolbar,
        Bounds::new(point(px(24.), px(48.)), extent),
        WindowPolicy::toolbar(window_token()),
    )
    .await
}

#[cfg(target_os = "macos")]
fn macos_panel_bounds(
    panel: toolbar::Panel,
    bar: Bounds<Pixels>,
    screen: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let desired = panel.size();
    let extent = size(
        desired.width.min(screen.size.width),
        desired.height.min(screen.size.height),
    );
    let gap = px(8.);
    let below = bar.bottom() + gap;
    let above = bar.top() - gap - extent.height;
    let y = if below + extent.height <= screen.size.height || above < px(0.) {
        below.clamp(px(0.), screen.size.height - extent.height)
    } else {
        above
    };
    let x = bar.left().clamp(px(0.), screen.size.width - extent.width);
    Bounds::new(screen.origin + point(x, y), extent)
}

async fn open_panel(
    cx: &mut AsyncApp,
    app: &Entity<App>,
    display: &Display,
    toolbar: &str,
    bounds: Bounds<Pixels>,
) -> WindowHandle<View> {
    open_surface(
        cx,
        app,
        Surface::Panel(display.key.clone()),
        bounds,
        WindowPolicy::panel(window_token(), display.id, toolbar.to_owned()),
    )
    .await
    .0
}

#[cfg(target_os = "linux")]
fn layer_window_kind(surface: &Surface) -> WindowKind {
    use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
    WindowKind::LayerShell(LayerShellOptions {
        namespace: "org.epicpen.EpicPen".into(),
        // Keep the controls above the ink even if the compositor maps ink last.
        layer: if matches!(surface, Surface::Ink(_)) {
            Layer::Top
        } else {
            Layer::Overlay
        },
        anchor: Anchor::all(),
        exclusive_zone: Some(px(-1.)),
        keyboard_interactivity: KeyboardInteractivity::OnDemand,
        ..Default::default()
    })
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
