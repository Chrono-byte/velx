use crate::model::Point;
use crate::platform::{Display, WindowPolicy, WindowRole};
use futures_lite::StreamExt;
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

const PROTOCOL_VERSION: u32 = 6;
const DESTINATION: &str = "org.gnome.Shell";
const PATH: &str = "/org/gnome/Shell/Extensions/EpicPenRust";
const INTERFACE: &str = "org.gnome.Shell.Extensions.EpicPenRust1";

#[derive(Deserialize)]
struct Monitor {
    id: u32,
    key: String,
    primary: bool,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f32,
}
#[derive(Deserialize)]
struct Snapshot {
    version: u32,
    monitors: Vec<Monitor>,
    cursor: Point,
}
#[derive(Deserialize)]
struct WindowGeometry {
    token: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}
#[derive(Deserialize)]
struct Status {
    windows: Vec<WindowGeometry>,
}

fn toolbar_bounds(
    window: WindowGeometry,
) -> Option<gpui::Bounds<gpui::Pixels>> {
    ([window.x, window.y, window.width, window.height]
        .iter()
        .all(|value| value.is_finite())
        && window.width > 0.
        && window.height > 0.)
        .then(|| {
            gpui::Bounds::new(
                gpui::point(gpui::px(window.x), gpui::px(window.y)),
                gpui::size(gpui::px(window.width), gpui::px(window.height)),
            )
        })
}
#[derive(Serialize)]
struct Open {
    version: u32,
}

enum Update {
    Snapshot(String),
    Cursor(Point),
    Toolbar(String, Option<gpui::Bounds<gpui::Pixels>>),
}

enum Command {
    Configure(bool),
    Toolbar,
    Register(WindowPolicy),
    Close,
}

pub struct GnomeDesktop {
    events: mpsc::Receiver<Result<Update, String>>,
    commands: async_channel::Sender<Command>,
    wake: Arc<Mutex<Option<crate::wake::Wake>>>,
    configuration: Option<(bool, bool, bool)>,
    displays: Vec<Display>,
    cursor: Option<Point>,
    healthy: bool,
    toolbar: Option<gpui::Bounds<gpui::Pixels>>,
    toolbar_token: Option<String>,
}
impl GnomeDesktop {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::too_many_lines,
        reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional. Keep the UI construction or protocol sequence together in execution order."
    )]
    pub fn connect() -> Result<Self, String> {
        let connection = zbus::blocking::connection::Builder::session()
            .map_err(|e| e.to_string())?
            .method_timeout(Duration::from_secs(3))
            .build()
            .map_err(|e| e.to_string())?;
        let request = serde_json::to_string(&Open {
            version: PROTOCOL_VERSION,
        })
        .map_err(|e| e.to_string())?;
        let (events_tx, events) = mpsc::channel();
        let (commands, commands_rx) = async_channel::unbounded();
        let wake: Arc<Mutex<Option<crate::wake::Wake>>> = Arc::default();
        let worker_wake = wake.clone();
        let worker_connection = connection.inner().clone();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = futures_lite::future::block_on(async {
                let proxy = zbus::Proxy::new(
                    &worker_connection,
                    DESTINATION,
                    PATH,
                    INTERFACE,
                )
                .await
                .map_err(|e| e.to_string())?;
                let mut signals = proxy
                    .receive_all_signals()
                    .await
                    .map_err(|e| e.to_string())?;
                let mut owners = proxy
                    .receive_owner_changed()
                    .await
                    .map_err(|e| e.to_string())?;
                let response: String = proxy
                    .call("Open", &(request,))
                    .await
                    .map_err(|e| e.to_string())?;
                let _ = ready_tx.send(Ok(response));
                let mut toolbar_token: Option<String> = None;
                loop {
                    enum Event {
                        Signal(Option<zbus::Message>),
                        Owner,
                        Command(Result<Command, async_channel::RecvError>),
                    }
                    let event = futures_lite::future::race(
                        async { Event::Signal(signals.next().await) },
                        futures_lite::future::race(
                            async {
                                owners.next().await;
                                Event::Owner
                            },
                            async { Event::Command(commands_rx.recv().await) },
                        ),
                    )
                    .await;
                    let update =
                        match event {
                            Event::Signal(Some(message))
                                if message.header().member().is_some_and(
                                    |m| m.as_str() == "Changed",
                                ) =>
                            {
                                let (json,): (String,) = message
                                    .body()
                                    .deserialize()
                                    .map_err(|e| e.to_string())?;
                                Update::Snapshot(json)
                            }
                            Event::Signal(Some(message))
                                if message.header().member().is_some_and(
                                    |m| m.as_str() == "Cursor",
                                ) =>
                            {
                                let (x, y): (f64, f64) = message
                                    .body()
                                    .deserialize()
                                    .map_err(|e| e.to_string())?;
                                Update::Cursor(Point::new(x as f32, y as f32))
                            }
                            Event::Signal(Some(message))
                                if message.header().member().is_some_and(
                                    |m| m.as_str() == "Toolbar",
                                ) =>
                            {
                                let (json,): (String,) = message
                                    .body()
                                    .deserialize()
                                    .map_err(|e| e.to_string())?;
                                let window: WindowGeometry =
                                    serde_json::from_str(&json)
                                        .map_err(|e| e.to_string())?;
                                let token = window.token.clone();
                                let bounds = toolbar_bounds(window);
                                Update::Toolbar(token, bounds)
                            }
                            Event::Command(Ok(Command::Toolbar)) => {
                                let json: String = proxy
                                    .call("Status", &())
                                    .await
                                    .map_err(|e| e.to_string())?;
                                let status: Status =
                                    serde_json::from_str(&json)
                                        .map_err(|e| e.to_string())?;
                                if let Some(token) = toolbar_token.clone() {
                                    Update::Toolbar(
                                        token.clone(),
                                        status
                                            .windows
                                            .into_iter()
                                            .find(|w| w.token == token)
                                            .and_then(toolbar_bounds),
                                    )
                                } else {
                                    continue;
                                }
                            }
                            Event::Command(Ok(Command::Configure(cursor))) => {
                                proxy
                                    .call::<_, _, ()>("Configure", &(cursor,))
                                    .await
                                    .map_err(|e| e.to_string())?;
                                continue;
                            }
                            Event::Command(Ok(Command::Register(policy))) => {
                                let json = serde_json::to_string(&policy)
                                    .map_err(|e| e.to_string())?;
                                proxy
                                    .call::<_, _, ()>("Register", &(json,))
                                    .await
                                    .map_err(|e| e.to_string())?;
                                if policy.role == WindowRole::Toolbar {
                                    toolbar_token = Some(policy.token.clone());
                                }
                                continue;
                            }
                            Event::Command(Ok(Command::Close) | Err(_)) => {
                                let _ =
                                    proxy.call::<_, _, ()>("Close", &()).await;
                                return Ok::<(), String>(());
                            }
                            Event::Signal(Some(message))
                                if message.header().member().is_some_and(
                                    |m| m.as_str() != "Closed",
                                ) =>
                            {
                                continue;
                            }
                            _ => {
                                return Err(
                                    "The GNOME companion disconnected.".into(),
                                );
                            }
                        };
                    if events_tx.send(Ok(update)).is_err() {
                        return Ok(());
                    }
                    if let Some(ctx) = worker_wake
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .as_ref()
                    {
                        ctx.request_repaint();
                    }
                }
            });
            if let Err(error) = result {
                let _ = ready_tx.send(Err(error.clone()));
                let _ = events_tx.send(Err(error));
                if let Some(ctx) = worker_wake
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                {
                    ctx.request_repaint();
                }
            }
        });
        let response = ready_rx.recv().map_err(|e| e.to_string())?.map_err(|error| {
            format!("Could not open the native Wayland session. Install or update and enable the Velx GNOME 50 companion using README.md, then restart the app. Use --backend=x11 to select XWayland explicitly. Bridge: {error}")
        })?;
        let mut desktop = Self {
            events,
            commands,
            wake,
            configuration: None,
            displays: Vec::new(),
            cursor: None,
            healthy: true,
            toolbar: None,
            toolbar_token: None,
        };
        desktop.apply(&response)?;
        Ok(desktop)
    }
    fn apply(&mut self, json: &str) -> Result<(), String> {
        let snapshot: Snapshot = serde_json::from_str(json)
            .map_err(|e| format!("Invalid GNOME bridge response: {e}"))?;
        if snapshot.version != PROTOCOL_VERSION {
            return Err(
                "The GNOME companion uses an incompatible protocol.".into()
            );
        }
        let displays = convert_monitors(snapshot.monitors)?;
        self.displays = displays;
        self.cursor = snapshot.cursor.finite().then_some(snapshot.cursor);
        Ok(())
    }
    pub fn drain_events(&mut self) -> Result<(), String> {
        if !self.healthy {
            return Err(
                "The Wayland companion disconnected. Re-enable it and restart Velx.".into(),
            );
        }
        while let Ok(event) = self.events.try_recv() {
            if let Err(error) = event.and_then(|update| match update {
                Update::Snapshot(json) => self.apply(&json),
                Update::Toolbar(token, bounds) => {
                    if self.toolbar_token.as_deref() != Some(&token) {
                        return Ok(());
                    }
                    self.toolbar = bounds;
                    Ok(())
                }
                Update::Cursor(point) => {
                    self.cursor = point.finite().then_some(point);
                    Ok(())
                }
            }) {
                self.healthy = false;
                return Err(error);
            }
        }
        Ok(())
    }
    pub fn configure(
        &mut self,
        ctx: &crate::wake::Wake,
        halo: bool,
        hide: bool,
        passthrough: bool,
    ) {
        *self.wake.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(ctx.clone());
        let configuration = (halo, hide, passthrough);
        if self.configuration != Some(configuration) {
            ctx.request_repaint();
            self.configuration = Some(configuration);
            let _ = self.commands.try_send(Command::Configure(halo));
        }
    }
    pub fn refresh_toolbar(&mut self) {
        if !self.healthy {
            return;
        }
        let _ = self.commands.try_send(Command::Toolbar);
    }
    pub fn register_window(&mut self, policy: WindowPolicy) {
        if !self.healthy {
            return;
        }
        if policy.role == WindowRole::Toolbar {
            self.toolbar_token = Some(policy.token.clone());
        }
        let _ = self.commands.try_send(Command::Register(policy));
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "Logical pixel coordinates and text layout use f32; subpixel rounding is intentional."
    )]
    pub fn toolbar_bounds(&self) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.toolbar.or_else(|| {
            if self.healthy {
                return None;
            }
            let primary = self
                .displays
                .iter()
                .find(|d| d.primary)
                .or_else(|| self.displays.first())?;
            Some(gpui::Bounds::new(
                gpui::point(
                    gpui::px(primary.x as f32 + 24.),
                    gpui::px(primary.y as f32 + 48.),
                ),
                gpui::size(gpui::px(472.), gpui::px(56.)),
            ))
        })
    }
    pub fn displays(&self) -> Vec<Display> {
        self.displays.clone()
    }
    pub fn cursor(&self) -> Option<Point> {
        self.cursor
    }
    pub fn healthy(&self) -> bool {
        self.healthy
    }
}
impl Drop for GnomeDesktop {
    fn drop(&mut self) {
        let _ = self.commands.try_send(Command::Close);
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional. Logical pixel coordinates and text layout use f32; subpixel rounding is intentional. Pixel extents are nonnegative; float-to-integer casts saturate at the native bounds."
)]
fn convert_monitors(monitors: Vec<Monitor>) -> Result<Vec<Display>, String> {
    if monitors.is_empty() || monitors.len() > 64 {
        return Err(
            "The Wayland compositor reported no usable displays.".into()
        );
    }
    monitors
        .into_iter()
        .map(|m| {
            if m.width == 0
                || m.height == 0
                || m.width > 32768
                || m.height > 32768
                || !m.scale.is_finite()
                || !(0.5..=8.0).contains(&m.scale)
            {
                return Err(
                    "The Wayland compositor reported invalid display geometry."
                        .into(),
                );
            }
            Ok(Display {
                id: m.id,
                primary: m.primary,
                key: format!("wayland-{}", m.key),
                title: format!("Monitor {}", m.id),
                x: m.x,
                y: m.y,
                width: (m.width as f32 * m.scale).round() as u32,
                height: (m.height as f32 * m.scale).round() as u32,
                scale: m.scale,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn monitor() -> Monitor {
        Monitor {
            id: 0,
            key: "test".into(),
            primary: true,
            x: -1280,
            y: 0,
            width: 1280,
            height: 800,
            scale: 1.25,
        }
    }
    #[test]
    fn fractional_wayland_geometry_preserves_logical_origin_and_pixel_extents()
    {
        let d = convert_monitors(vec![monitor()]).unwrap().remove(0);
        assert_eq!((d.x, d.y, d.width, d.height), (-1280, 0, 1600, 1000));
    }
    #[test]
    fn invalid_or_empty_monitor_lists_are_rejected() {
        assert!(convert_monitors(Vec::new()).is_err());
        let mut m = monitor();
        m.scale = f32::NAN;
        assert!(convert_monitors(vec![m]).is_err());
    }

    #[test]
    fn window_policy_uses_generic_roles_and_snake_case_wire_values() {
        let policy = WindowPolicy::monitor_overlay(
            "epw-0123456789abcdef0123456789abcdef".into(),
            2,
        );
        let value = serde_json::to_value(&policy).unwrap();
        assert_eq!(value["role"], "monitor_overlay");
        assert_eq!(value["placement"], "monitor_bounds");
        assert_eq!(value["stacking"], "above");
        assert_eq!(value["workspace"], "all");
        assert_eq!(value["tasklist"], "hidden");
        assert_eq!(
            serde_json::from_value::<WindowPolicy>(value).unwrap(),
            policy
        );
    }
}
