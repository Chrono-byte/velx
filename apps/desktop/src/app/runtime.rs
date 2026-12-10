use super::{App, Edit, icons, persistence, toolbar, windows};
use crate::{
    model::{Settings, Tool},
    platform::{Desktop, Display},
};
use gpui::AppContext;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

impl App {
    fn repaint_delay(&self) -> Option<Duration> {
        let now = self.now();
        let fade = self.editor.repaint_delay(now);
        let halo = (self.preferences.cursor_halo
            && !self.desktop.as_ref().is_some_and(Desktop::is_wayland))
        .then_some(Duration::from_millis(16));
        let capture = self.capture.next_repaint(Instant::now());
        [fade, halo, capture].into_iter().flatten().min()
    }

    fn capture_tick(&mut self) {
        if let Some(status) = self.capture.tick(
            &self.displays,
            self.desktop.as_ref(),
            &self.screenshot_folder,
            &self.ctx,
            Instant::now(),
        ) {
            self.status = status;
        }
    }

    pub(super) fn snapshot(&self) -> persistence::Persisted {
        let style = self.editor.style();
        persistence::Persisted {
            settings: Settings {
                color: style.color,
                sizes: style.sizes,
                fade: style.fade,
                pen_pressure: style.pen_pressure,
                shape: style.shape.clone(),
                background: self.preferences.background,
                cursor_halo: self.preferences.cursor_halo,
                save_ink: self.preferences.save_ink,
            },
            boards: if self.preferences.save_ink {
                self.editor.persisted_boards()
            } else {
                BTreeMap::new()
            },
            screenshot_folder: self.screenshot_folder.clone(),
        }
    }

    fn save(&self) -> Result<(), String> {
        persistence::save_state(&persistence::state_path(), &self.snapshot())
    }

    pub(super) fn hidden(&self) -> bool {
        self.ghost || self.capture.busy()
    }

    pub(super) fn passthrough(&self) -> bool {
        self.capture.busy()
            || !self.desktop.as_ref().is_none_or(Desktop::healthy)
            || ((self.editor.tool() == Tool::Cursor || !self.ink_visible)
                && !self.capture.selecting())
    }

    fn tick(&mut self) {
        if let Some(desktop) = &mut self.desktop
            && desktop.healthy()
            && let Err(error) = desktop.drain_events()
        {
            self.finish_input(false);
            self.editor.edit(Edit::Tool(Tool::Cursor), self.now());
            self.ink_visible = false;
            self.ghost = false;
            self.toolbar_state.panel = None;
            self.capture.reset();
            self.status =
                format!("Wayland companion disconnected. Enable it and restart the app. {error}");
        }
        if let Some(displays) = self.desktop.as_ref().and_then(Desktop::current_displays)
            && !displays.is_empty()
            && displays != self.displays
        {
            let selected_key = self.displays.get(self.selected).map(|d| d.key.clone());
            self.finish_input(true);
            self.displays = displays;
            self.selected = self
                .displays
                .iter()
                .position(|d| Some(&d.key) == selected_key.as_ref())
                .or_else(|| self.displays.iter().position(|d| d.primary))
                .unwrap_or(0);
            self.capture.displays_changed();
        }
        if let Some(hotkeys) = &mut self.hotkeys {
            let actions = hotkeys.drain();
            if let Some(errors) = hotkeys.errors() {
                self.hotkey_errors = errors;
            }
            if self.ghost && !hotkeys.can_restore_toolbar() {
                self.ghost = false;
            }
            for action in actions {
                self.action(action);
            }
        }
        self.capture_tick();
        self.editor.prune(self.now());
        self.cursor = self
            .preferences
            .cursor_halo
            .then(|| self.desktop.as_ref().and_then(Desktop::cursor))
            .flatten();
        let hide = self.hidden();
        let passthrough = self.passthrough();
        if let Some(desktop) = &mut self.desktop {
            desktop.configure(&self.ctx, self.preferences.cursor_halo, hide, passthrough);
        }
    }
}

pub(crate) fn run(mut desktop: Desktop, mut displays: Vec<Display>) {
    gpui_platform::application().run(move |cx| {
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
        if desktop.is_layer_shell() {
            desktop.refresh_layer_displays(cx);
            displays = desktop.current_displays().unwrap_or_default();
            if displays.is_empty() {
                eprintln!("Velx: The Wayland compositor reported no usable displays.");
                cx.quit();
                return;
            }
        }
        icons::install(cx);
        if let Err(error) = crate::fonts::install(cx) {
            eprintln!("Could not load bundled font: {error}");
            cx.quit();
            return;
        }
        let (wake, receiver) = super::Wake::channel();
        let app = cx.new(|_| App::new(wake, displays, desktop));
        #[cfg(target_os = "macos")]
        cx.observe_displays({
            let app = app.clone();
            move |_, cx| {
                app.update(cx, |app, _| {
                    if let Some(desktop) = &mut app.desktop {
                        desktop.refresh_displays();
                        app.ctx.request_repaint();
                    }
                });
            }
        })
        .detach();
        let quit_app = app.clone();
        cx.on_app_quit(move |cx| {
            quit_app.update(cx, |app, _| {
                app.finish_input(true);
                if let Err(error) = app.save() {
                    eprintln!("Could not save Velx state: {error}");
                }
            });
            async {}
        })
        .detach();
        cx.spawn(async move |cx| {
            let mut windows = windows::Windows::new(cx, &app).await;
            app.update(cx, |app, _| {
                app.ctx.request_repaint();
                if let Some(desktop) = &mut app.desktop {
                    desktop.refresh_toolbar();
                }
            });
            let mut saved_at = Instant::now();
            loop {
                let delay = app.read_with(cx, |app, _| {
                    let delay = app
                        .repaint_delay()
                        .unwrap_or(Duration::from_secs(30))
                        .min(Duration::from_secs(30));
                    if app.desktop.as_ref().is_some_and(Desktop::is_layer_shell) {
                        delay.min(Duration::from_secs(2))
                    } else {
                        delay
                    }
                });
                futures_lite::future::race(
                    async {
                        let _ = receiver.recv().await;
                    },
                    async {
                        cx.background_executor().timer(delay).await;
                    },
                )
                .await;
                cx.update(|cx| {
                    app.update(cx, |app, cx| {
                        if let Some(desktop) = &mut app.desktop {
                            desktop.refresh_layer_displays(cx);
                        }
                        app.tick();
                        if saved_at.elapsed() >= Duration::from_secs(30) {
                            if let Err(error) = app.save() {
                                eprintln!("Could not autosave Velx state: {error}");
                            }
                            saved_at = Instant::now();
                        }
                        if app.toolbar_state.panel.is_none()
                            && (!app.status.is_empty() || app.capture.selecting())
                        {
                            app.toolbar_state.panel = Some(toolbar::Panel::Status);
                        }
                        cx.notify();
                    });
                });
                windows.reconcile(cx, &app).await;
            }
        })
        .detach();
    });
}
