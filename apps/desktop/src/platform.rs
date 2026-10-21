use epic_pen_rs::model::Point;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};

pub fn application() -> gpui::Application {
    #[cfg(target_os = "windows")]
    {
        gpui::Application::with_platform(std::rc::Rc::new(
            gpui_windows::WindowsPlatform::new(false)
                .expect("failed to initialize Windows platform"),
        ))
    }
    #[cfg(not(target_os = "windows"))]
    {
        gpui_platform::application()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: u32,
    pub primary: bool,
    pub key: String,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    Toolbar,
    MonitorOverlay,
    Panel,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    PrimaryToolbar,
    MonitorBounds,
    ToolbarAdjacent,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stacking {
    Above,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Workspace {
    All,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tasklist {
    Hidden,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WindowPolicy {
    pub token: String,
    pub role: WindowRole,
    pub placement: Placement,
    pub monitor: Option<u32>,
    pub anchor: Option<String>,
    pub offset_y: Option<i32>,
    pub stacking: Stacking,
    pub workspace: Workspace,
    pub tasklist: Tasklist,
}

impl Display {
    pub fn logical_bounds(&self, wayland: bool) -> gpui::Bounds<gpui::Pixels> {
        let origin_scale = if wayland { 1. } else { self.scale };
        gpui::Bounds::new(
            gpui::point(
                gpui::px(self.x as f32 / origin_scale),
                gpui::px(self.y as f32 / origin_scale),
            ),
            gpui::size(
                gpui::px(self.width as f32 / self.scale),
                gpui::px(self.height as f32 / self.scale),
            ),
        )
    }
}

#[cfg(any(target_os = "windows", test))]
fn physical_contains(display: &Display, (x, y): (i64, i64)) -> bool {
    x >= display.x as i64
        && x < display.x as i64 + display.width as i64
        && y >= display.y as i64
        && y < display.y as i64 + display.height as i64
}

#[cfg(any(target_os = "windows", test))]
fn publish_displays(
    current: &std::sync::Mutex<Vec<Display>>,
    next: Vec<Display>,
    wake: &crate::wake::Wake,
) {
    if next.is_empty() {
        return;
    }
    let mut current = current.lock().unwrap_or_else(|e| e.into_inner());
    if *current != next {
        *current = next;
        wake.request_repaint();
    }
}

// Compare monitor positions in physical pixels first. Dividing each monitor's
// origin by its own scale can make mixed-DPI desktop rectangles overlap.
#[cfg(any(target_os = "windows", test))]
pub fn windows_panel_placement(
    displays: &[Display],
    toolbar: gpui::Bounds<gpui::Pixels>,
    toolbar_scale: f32,
) -> Option<(Display, gpui::Bounds<gpui::Pixels>)> {
    let center = toolbar.center();
    let x = f32::from(center.x) * toolbar_scale;
    let y = f32::from(center.y) * toolbar_scale;
    let display = displays
        .iter()
        .find(|d| {
            x >= d.x as f32
                && x < d.x as f32 + d.width as f32
                && y >= d.y as f32
                && y < d.y as f32 + d.height as f32
        })
        .or_else(|| displays.iter().find(|d| d.primary))
        .or_else(|| displays.first())?;
    Some((
        display.clone(),
        gpui::Bounds::new(
            gpui::point(
                gpui::px(
                    (f32::from(toolbar.origin.x) * toolbar_scale - display.x as f32)
                        / display.scale,
                ),
                gpui::px(
                    (f32::from(toolbar.origin.y) * toolbar_scale - display.y as f32)
                        / display.scale,
                ),
            ),
            gpui::size(
                gpui::px(f32::from(toolbar.size.width) * toolbar_scale / display.scale),
                gpui::px(f32::from(toolbar.size.height) * toolbar_scale / display.scale),
            ),
        ),
    ))
}

pub fn displays() -> Result<Vec<Display>, String> {
    let result: Result<Vec<_>, String> = xcap::Monitor::all()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|monitor| {
            let id = monitor.id().map_err(|e| e.to_string())?;
            // xcap 0.9 moved the old Windows name to friendly_name. Keep saved board keys.
            #[cfg(target_os = "windows")]
            let name = monitor.friendly_name();
            #[cfg(not(target_os = "windows"))]
            let name = monitor.name();
            let key = format!("{}-{id}", name.map_err(|e| e.to_string())?);
            let scale = monitor.scale_factor().unwrap_or(1.0);
            Ok(Display {
                id,
                primary: monitor.is_primary().map_err(|e| e.to_string())?,
                title: format!("Velx Ink {} {id}", std::process::id()),
                key,
                x: monitor.x().map_err(|e| e.to_string())?,
                y: monitor.y().map_err(|e| e.to_string())?,
                width: monitor.width().map_err(|e| e.to_string())?,
                height: monitor.height().map_err(|e| e.to_string())?,
                scale: if scale.is_finite() && scale > 0.0 {
                    scale
                } else {
                    1.0
                },
            })
        })
        .collect();
    let mut displays = result?;
    displays.sort_by(|a, b| a.key.cmp(&b.key));
    if displays.is_empty() {
        Err("No displays found. Check your desktop session and display permissions.".into())
    } else {
        Ok(displays)
    }
}

#[cfg(target_os = "linux")]
pub struct X11Desktop {
    connection: x11rb::rust_connection::RustConnection,
    root: u32,
    name_atom: u32,
    clients_atom: u32,
    restack_atom: u32,
    positioned: std::collections::HashSet<u32>,
}
#[cfg(target_os = "linux")]
impl X11Desktop {
    pub fn new() -> Result<Self, String> {
        use x11rb::{connection::Connection, protocol::xproto::ConnectionExt};
        let (connection, screen) = x11rb::connect(None).map_err(|e| e.to_string())?;
        let root = connection.setup().roots[screen].root;
        let name_atom = connection
            .intern_atom(false, b"_NET_WM_NAME")
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?
            .atom;
        let clients_atom = connection
            .intern_atom(false, b"_NET_CLIENT_LIST")
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?
            .atom;
        let restack_atom = connection
            .intern_atom(false, b"_NET_RESTACK_WINDOW")
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?
            .atom;
        Ok(Self {
            connection,
            root,
            name_atom,
            clients_atom,
            restack_atom,
            positioned: Default::default(),
        })
    }
    pub fn cursor(&self) -> Option<Point> {
        use x11rb::protocol::xproto::ConnectionExt;
        let p = self
            .connection
            .query_pointer(self.root)
            .ok()?
            .reply()
            .ok()?;
        Some(Point::new(p.root_x as f32, p.root_y as f32))
    }
    pub fn maintain(&mut self, frame: &gpui::Window, displays: &[Display]) {
        use x11rb::{
            connection::Connection,
            protocol::xproto::{
                AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask,
                StackMode,
            },
        };
        // X11 positions and extents are physical pixels, including negative monitor origins.
        // Configure after creation to avoid logical-coordinate ambiguity at mixed DPI.
        if self.positioned.len() < displays.len()
            && let Ok(cookie) = self.connection.get_property(
                false,
                self.root,
                self.clients_atom,
                AtomEnum::WINDOW,
                0,
                4096,
            )
            && let Ok(reply) = cookie.reply()
            && let Some(windows) = reply.value32()
        {
            for window in windows {
                if self.positioned.contains(&window) {
                    continue;
                }
                if let Ok(cookie) = self.connection.get_property(
                    false,
                    window,
                    self.name_atom,
                    AtomEnum::ANY,
                    0,
                    1024,
                ) && let Ok(reply) = cookie.reply()
                    && let Ok(name) = std::str::from_utf8(&reply.value)
                    && let Some(d) = displays.iter().find(|d| d.title == name)
                {
                    let values = ConfigureWindowAux::new()
                        .x(d.x)
                        .y(d.y)
                        .width(d.width)
                        .height(d.height);
                    if let Ok(cookie) = self.connection.configure_window(window, &values)
                        && cookie.check().is_ok()
                    {
                        self.positioned.insert(window);
                    }
                }
            }
        }
        if let Ok(handle) = HasWindowHandle::window_handle(frame) {
            let id = match handle.as_raw() {
                RawWindowHandle::Xlib(h) => Some(h.window as u32),
                RawWindowHandle::Xcb(h) => Some(h.window.get()),
                _ => None,
            };
            if let Some(id) = id {
                // Ask a reparenting window manager to raise the client, rather than
                // only restacking its child inside the manager's frame window.
                let request = ClientMessageEvent::new(
                    32,
                    id,
                    self.restack_atom,
                    [1, 0, StackMode::ABOVE.into(), 0, 0],
                );
                let _ = self.connection.send_event(
                    false,
                    self.root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    request,
                );
                let _ = self
                    .connection
                    .configure_window(id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
            }
        }
        let _ = self.connection.flush();
    }
}

#[cfg(target_os = "windows")]
pub struct Desktop {
    displays: std::sync::Arc<std::sync::Mutex<Vec<Display>>>,
    watcher: Option<std::sync::mpsc::Sender<()>>,
    toolbar_displays: Vec<Display>,
}
#[cfg(target_os = "windows")]
impl Desktop {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            displays: std::sync::Arc::new(std::sync::Mutex::new(displays()?)),
            watcher: None,
            toolbar_displays: Vec::new(),
        })
    }
    pub fn cursor(&self) -> Option<Point> {
        use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: GetCursorPos writes to an initialized, valid POINT pointer.
        if unsafe { GetCursorPos(&mut p) } != 0 {
            Some(Point::new(p.x as f32, p.y as f32))
        } else {
            None
        }
    }
    pub fn maintain(&mut self, frame: &gpui::Window, displays: &[Display]) {
        // Recover a toolbar left on an unplugged screen, but do no native
        // placement/raising work during ordinary drawing.
        if displays == self.toolbar_displays {
            return;
        }
        self.toolbar_displays = displays.to_vec();
        use windows_sys::Win32::{
            Foundation::RECT,
            UI::WindowsAndMessaging::{
                GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
            },
        };
        if let Ok(handle) = HasWindowHandle::window_handle(frame)
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            let hwnd = handle.hwnd.get() as _;
            let mut rect = RECT::default();
            // SAFETY: GPUI owns the HWND and rect is valid writable storage.
            unsafe {
                if GetWindowRect(hwnd, &mut rect) != 0 {
                    let center = (
                        (rect.left as i64 + rect.right as i64) / 2,
                        (rect.top as i64 + rect.bottom as i64) / 2,
                    );
                    if !displays.iter().any(|d| physical_contains(d, center))
                        && let Some(d) = displays
                            .iter()
                            .find(|d| d.primary)
                            .or_else(|| displays.first())
                    {
                        SetWindowPos(
                            hwnd,
                            std::ptr::null_mut(),
                            d.x + (24. * d.scale) as i32,
                            d.y + (48. * d.scale) as i32,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
                        );
                    }
                }
            }
        }
    }
}

/// Use the owned HWND rather than searching for a title (surface tokens and
/// monitor titles differ). Win32 placement is in physical desktop coordinates.
#[cfg(target_os = "windows")]
pub fn place_overlay(window: &gpui::Window, display: &Display) {
    use windows_sys::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos},
    };
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        let hwnd = handle.hwnd.get() as _;
        let mut rect = RECT::default();
        // SAFETY: GPUI owns this live HWND; the rectangle is valid writable storage.
        unsafe {
            if GetWindowRect(hwnd, &mut rect) != 0
                && rect.left == display.x
                && rect.top == display.y
                && rect.right - rect.left == display.width as i32
                && rect.bottom - rect.top == display.height as i32
            {
                return;
            }
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                display.x,
                display.y,
                display.width as i32,
                display.height as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Auto,
    X11,
    Wayland,
    LayerShell,
}
impl Backend {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "auto" => Ok(Self::Auto),
            "x11" => Ok(Self::X11),
            "wayland" => Ok(Self::Wayland),
            "layer-shell" => Ok(Self::LayerShell),
            _ => Err(format!(
                "Unknown backend {value:?}; expected auto, wayland, layer-shell, or x11."
            )),
        }
    }
}

#[cfg(target_os = "linux")]
pub enum Desktop {
    X11(Box<X11Desktop>),
    Wayland(crate::gnome::GnomeDesktop),
    LayerShell(Vec<Display>),
}
#[cfg(target_os = "linux")]
impl Desktop {
    pub fn connect(backend: Backend) -> Result<(Self, Vec<Display>), String> {
        let wayland = matches!(backend, Backend::Wayland | Backend::LayerShell)
            || (backend == Backend::Auto
                && (std::env::var_os("WAYLAND_DISPLAY").is_some()
                    || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland")));
        if wayland {
            let supported = crate::layer_shell::supported()?;
            if supported {
                // Outputs are enumerated after GPUI opens its Wayland connection.
                return Ok((Self::LayerShell(Vec::new()), Vec::new()));
            }
            if backend == Backend::LayerShell {
                return Err("The compositor does not support zwlr_layer_shell_v1. Use --backend=wayland with the GNOME companion, or --backend=x11.".into());
            }
            let desktop = crate::gnome::GnomeDesktop::connect()?;
            let displays = desktop.displays();
            Ok((Self::Wayland(desktop), displays))
        } else {
            let desktop = X11Desktop::new()?;
            Ok((Self::X11(Box::new(desktop)), displays()?))
        }
    }
    pub fn is_wayland(&self) -> bool {
        matches!(self, Self::Wayland(_) | Self::LayerShell(_))
    }
    pub fn drain_events(&mut self) -> Result<(), String> {
        match self {
            Self::X11(_) | Self::LayerShell(_) => Ok(()),
            Self::Wayland(d) => d.drain_events(),
        }
    }
    pub fn configure(
        &mut self,
        ctx: &crate::wake::Wake,
        halo: bool,
        hide: bool,
        passthrough: bool,
    ) {
        if let Self::Wayland(d) = self {
            d.configure(ctx, halo, hide, passthrough);
        }
    }
    pub fn current_displays(&self) -> Option<Vec<Display>> {
        match self {
            Self::X11(_) => None,
            Self::Wayland(d) => Some(d.displays()),
            Self::LayerShell(displays) => Some(displays.clone()),
        }
    }
    pub fn healthy(&self) -> bool {
        match self {
            Self::X11(_) | Self::LayerShell(_) => true,
            Self::Wayland(d) => d.healthy(),
        }
    }
    pub fn cursor(&self) -> Option<Point> {
        match self {
            Self::X11(d) => d.cursor(),
            Self::Wayland(d) => d.cursor(),
            Self::LayerShell(_) => None,
        }
    }
    pub fn maintain(&mut self, frame: &gpui::Window, displays: &[Display]) {
        if let Self::X11(d) = self {
            d.maintain(frame, displays);
        }
    }
    pub fn register_window(&mut self, policy: WindowPolicy) {
        if let Self::Wayland(desktop) = self {
            desktop.register_window(policy);
        }
    }
}

#[cfg(target_os = "windows")]
impl Desktop {
    pub fn connect(backend: Backend) -> Result<(Self, Vec<Display>), String> {
        if backend != Backend::Auto {
            return Err("Backend selection is only supported on Linux.".into());
        }
        let desktop = Self::new()?;
        let displays = desktop.current_displays().unwrap_or_default();
        Ok((desktop, displays))
    }
    pub fn is_wayland(&self) -> bool {
        false
    }
    pub fn drain_events(&mut self) -> Result<(), String> {
        Ok(())
    }
    pub fn configure(
        &mut self,
        ctx: &crate::wake::Wake,
        _halo: bool,
        _hide: bool,
        _passthrough: bool,
    ) {
        if self.watcher.is_some() {
            return;
        }
        let (stop, receiver) = std::sync::mpsc::channel();
        let current = self.displays.clone();
        let wake = ctx.clone();
        // Enumerating displays can touch graphics drivers. Keep that work off
        // the UI/input thread and wake it only for an actual topology change.
        let started = std::thread::Builder::new()
            .name("velx-displays".into())
            .spawn(move || {
                while matches!(
                    receiver.recv_timeout(std::time::Duration::from_secs(2)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                ) {
                    if let Ok(next) = displays() {
                        publish_displays(&current, next, &wake);
                    }
                }
            });
        if started.is_ok() {
            self.watcher = Some(stop);
        }
    }
    pub fn current_displays(&self) -> Option<Vec<Display>> {
        Some(
            self.displays
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        )
    }
    pub fn healthy(&self) -> bool {
        true
    }
}

impl Desktop {
    pub fn is_layer_shell(&self) -> bool {
        #[cfg(target_os = "linux")]
        return matches!(self, Self::LayerShell(_));
        #[cfg(not(target_os = "linux"))]
        false
    }

    pub fn refresh_layer_displays(&mut self, cx: &gpui::App) {
        #[cfg(target_os = "linux")]
        if let Self::LayerShell(displays) = self {
            *displays = crate::layer_shell::displays(cx);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = cx;
    }

    pub fn refresh_toolbar(&mut self) {
        #[cfg(target_os = "linux")]
        if let Self::Wayland(desktop) = self {
            desktop.refresh_toolbar();
        }
    }
    pub fn toolbar_bounds(&self, window: &gpui::Window) -> Option<gpui::Bounds<gpui::Pixels>> {
        #[cfg(target_os = "linux")]
        if let Self::LayerShell(displays) = self {
            let display = displays.iter().find(|d| d.primary)?;
            return Some(gpui::Bounds::new(
                gpui::point(
                    gpui::px(display.x as f32 + 24.),
                    gpui::px(display.y as f32 + 48.),
                ),
                window.viewport_size(),
            ));
        }
        #[cfg(target_os = "linux")]
        if let Self::Wayland(desktop) = self {
            return desktop.toolbar_bounds();
        }
        #[cfg(target_os = "linux")]
        if let Self::X11(desktop) = self {
            use x11rb::protocol::xproto::ConnectionExt;
            let handle = HasWindowHandle::window_handle(window).ok()?;
            if let RawWindowHandle::Xcb(handle) = handle.as_raw() {
                let origin = desktop
                    .connection
                    .translate_coordinates(handle.window.get(), desktop.root, 0, 0)
                    .ok()?
                    .reply()
                    .ok()?;
                let geometry = desktop
                    .connection
                    .get_geometry(handle.window.get())
                    .ok()?
                    .reply()
                    .ok()?;
                let scale = window.scale_factor();
                return Some(gpui::Bounds::new(
                    gpui::point(
                        gpui::px(origin.dst_x as f32 / scale),
                        gpui::px(origin.dst_y as f32 / scale),
                    ),
                    gpui::size(
                        gpui::px(geometry.width as f32 / scale),
                        gpui::px(geometry.height as f32 / scale),
                    ),
                ));
            }
        }
        Some(window.bounds())
    }
}

pub enum CaptureSource {
    Monitor(u32),
    #[cfg(target_os = "linux")]
    Portal,
}
impl CaptureSource {
    pub fn capture(self, region: Option<[u32; 4]>) -> Result<image::RgbaImage, String> {
        let id = match self {
            Self::Monitor(id) => id,
            #[cfg(target_os = "linux")]
            Self::Portal => return crate::portals::capture(),
        };
        let monitor = xcap::Monitor::all()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|m| m.id().ok() == Some(id))
            .ok_or("The selected display was disconnected.")?;
        let image = monitor.capture_image().map_err(|e| e.to_string())?;
        if let Some([x, y, w, h]) = region {
            if x >= image.width() || y >= image.height() {
                return Err("Selected region is outside the display.".into());
            }
            Ok(image::imageops::crop_imm(
                &image,
                x,
                y,
                w.min(image.width() - x),
                h.min(image.height() - y),
            )
            .to_image())
        } else {
            Ok(image)
        }
    }
}
impl Desktop {
    pub fn uses_capture_portal(&self) -> bool {
        cfg!(target_os = "linux")
            && (std::env::var_os("WAYLAND_DISPLAY").is_some()
                || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland"))
    }
    pub fn capture_source(&self, display: &Display) -> CaptureSource {
        #[cfg(target_os = "linux")]
        if self.uses_capture_portal() {
            return CaptureSource::Portal;
        }
        CaptureSource::Monitor(display.id)
    }
}

/// GPUI's portable input region currently only changes the Wayland surface.
/// Apply the equivalent native operation on X11 and Windows too.
#[cfg(any(target_os = "windows", test))]
fn native_region_rect(
    bounds: gpui::Bounds<gpui::Pixels>,
    scale: f32,
    offset: (i32, i32),
) -> [i32; 4] {
    [
        (f32::from(bounds.left()) * scale).floor() as i32 + offset.0,
        (f32::from(bounds.top()) * scale).floor() as i32 + offset.1,
        (f32::from(bounds.right()) * scale).ceil() as i32 + offset.0,
        (f32::from(bounds.bottom()) * scale).ceil() as i32 + offset.1,
    ]
}

pub fn input_region(window: &gpui::Window, regions: &[gpui::Bounds<gpui::Pixels>]) {
    window.set_input_region(Some(regions));
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    #[cfg(target_os = "linux")]
    if let RawWindowHandle::Xcb(handle) = handle.as_raw() {
        let scale = window.scale_factor();
        use x11rb::{
            connection::Connection,
            protocol::{
                shape::{ConnectionExt as _, SK, SO},
                xproto::{ClipOrdering, Rectangle},
            },
        };
        let rectangles: Vec<_> = regions
            .iter()
            .map(|r| Rectangle {
                x: (f32::from(r.origin.x) * scale) as i16,
                y: (f32::from(r.origin.y) * scale) as i16,
                width: (f32::from(r.size.width) * scale) as u16,
                height: (f32::from(r.size.height) * scale) as u16,
            })
            .collect();
        thread_local! { static CONNECTION: Option<x11rb::rust_connection::RustConnection> = x11rb::connect(None).ok().map(|(c,_)| c); }
        CONNECTION.with(|connection| {
            if let Some(connection) = connection {
                let _ = connection.shape_rectangles(
                    SO::SET,
                    SK::INPUT,
                    ClipOrdering::UNSORTED,
                    handle.window.get(),
                    0,
                    0,
                    &rectangles,
                );
                let _ = connection.flush();
            }
        });
    }
    #[cfg(target_os = "windows")]
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes,
            SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        };
        // SAFETY: GPUI owns a live HWND. Windows takes ownership of a successfully
        // applied region; failed region objects are released here.
        unsafe {
            let hwnd = handle.hwnd.get() as _;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            // Keep the composition style stable while switching tools. Removing
            // WS_EX_LAYERED for Pen can change how DWM treats the desktop below.
            let layered = style | WS_EX_LAYERED as isize;
            let next = if regions.is_empty() {
                layered | WS_EX_TRANSPARENT as isize
            } else {
                layered & !(WS_EX_TRANSPARENT as isize)
            };
            if next != style {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            }
            if style & WS_EX_LAYERED as isize == 0 {
                // A newly layered window must be initialized. The DirectComposition
                // swap chain supplies per-pixel alpha; do not attenuate it here.
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
            use windows_sys::Win32::{
                Foundation::{POINT, RECT},
                Graphics::Gdi::{
                    ClientToScreen, CombineRgn, CreateRectRgn, DeleteObject, RGN_OR, SetWindowRgn,
                },
                UI::WindowsAndMessaging::GetWindowRect,
            };
            if let Some(bounds) = regions.first() {
                let scale = window.scale_factor();
                let mut client = POINT::default();
                let mut frame = RECT::default();
                // Regions use window coordinates; GPUI bounds use client coordinates.
                // Translate even on borderless windows so DPI/native frame offsets
                // cannot clip the right/bottom padding or rounded corners.
                if ClientToScreen(hwnd, &mut client) == 0 || GetWindowRect(hwnd, &mut frame) == 0 {
                    return;
                }
                let offset = (client.x - frame.left, client.y - frame.top);
                let rect = |bounds: &gpui::Bounds<gpui::Pixels>| {
                    native_region_rect(*bounds, scale, offset)
                };
                let [left, top, right, bottom] = rect(bounds);
                let region = CreateRectRgn(left, top, right, bottom);
                for bounds in &regions[1..] {
                    let [left, top, right, bottom] = rect(bounds);
                    let part = CreateRectRgn(left, top, right, bottom);
                    if !part.is_null() {
                        CombineRgn(region, region, part, RGN_OR);
                        DeleteObject(part);
                    }
                }
                if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
                    DeleteObject(region);
                }
            } else {
                SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub fn move_panel(window: &gpui::Window, origin: gpui::Point<gpui::Pixels>) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    #[cfg(target_os = "linux")]
    if let RawWindowHandle::Xcb(handle) = handle.as_raw() {
        use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt};
        if let Ok((connection, _)) = x11rb::connect(None) {
            let scale = window.scale_factor();
            // Complete the move before this temporary connection closes. A flush
            // alone can leave the surface at GPUI's initial X11 position.
            if let Ok(cookie) = connection.configure_window(
                handle.window.get(),
                &ConfigureWindowAux::new()
                    .x((f32::from(origin.x) * scale) as i32)
                    .y((f32::from(origin.y) * scale) as i32),
            ) {
                let _ = cookie.check();
            }
        }
    }
}

/// Use managed X11 dock windows so the window manager keeps them above
/// fullscreen clients and exposes them to monitor placement and recovery.
pub fn prepare_window(window: &gpui::Window) {
    #[cfg(target_os = "windows")]
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        // SAFETY: GPUI owns a live HWND for the duration of configuration.
        unsafe { prepare_popup(handle.hwnd.get() as _) };
    }
    #[cfg(target_os = "linux")]
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Xcb(handle) = handle.as_raw()
    {
        prepare_x11_window(handle);
    }
}

#[cfg(target_os = "windows")]
unsafe fn prepare_popup(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DwmSetWindowAttribute,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, SPI_SETNONCLIENTMETRICS, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos,
        WM_SETTINGCHANGE, WS_OVERLAPPEDWINDOW, WS_POPUP,
    };
    // GPUI's PopUp kind uses style 0, which Win32 interprets as an overlapped
    // window. Explicit WS_POPUP removes native frames from transparent surfaces.
    // SAFETY: GPUI owns this live HWND; no pointers are retained.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            (style & !(WS_OVERLAPPEDWINDOW as isize)) | WS_POPUP as isize,
        );
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
        // GPUI caches the window/client size difference. Refresh its own
        // nonclient metrics after removing the native frame, otherwise resize
        // requests keep adding the old border and can trigger a repaint loop.
        SendMessageW(hwnd, WM_SETTINGCHANGE, SPI_SETNONCLIENTMETRICS as usize, 0);
        // The UI paints its own rounded borders. Native DWM outlines and
        // corner clipping must not decorate a transparent monitor surface.
        let border = DWMWA_COLOR_NONE;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&border as *const u32).cast(),
            std::mem::size_of_val(&border) as u32,
        );
        let corners = DWMWCP_DONOTROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&corners as *const i32).cast(),
            std::mem::size_of_val(&corners) as u32,
        );
    }
}

#[cfg(target_os = "linux")]
fn prepare_x11_window(handle: raw_window_handle::XcbWindowHandle) {
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, PropMode},
        wrapper::ConnectionExt as _,
    };
    if let Ok((connection, screen)) = x11rb::connect(None) {
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let atom = |name: &[u8]| -> Result<u32, Box<dyn std::error::Error>> {
                Ok(connection.intern_atom(false, name)?.reply()?.atom)
            };
            let id = handle.window.get();
            let window_type = atom(b"_NET_WM_WINDOW_TYPE")?;
            connection.change_property32(
                PropMode::REPLACE,
                id,
                window_type,
                AtomEnum::ATOM,
                &[atom(b"_NET_WM_WINDOW_TYPE_DOCK")?],
            )?;
            let state = atom(b"_NET_WM_STATE")?;
            let above = atom(b"_NET_WM_STATE_ABOVE")?;
            let root = connection.setup().roots[screen].root;
            connection.send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ClientMessageEvent::new(32, id, state, [1, above, 0, 1, 0]),
            )?;
            connection.flush()?;
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("Could not configure X11 overlay: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, px, size};

    fn monitor(x: i32, y: i32, width: u32, height: u32, scale: f32, primary: bool) -> Display {
        Display {
            id: u32::from(!primary),
            primary,
            key: x.to_string(),
            title: String::new(),
            x,
            y,
            width,
            height,
            scale,
        }
    }

    #[test]
    fn monitor_changes_wake_the_app_but_unchanged_or_failed_polls_do_not() {
        let initial = vec![monitor(0, 0, 1920, 1080, 1., true)];
        let current = std::sync::Mutex::new(initial.clone());
        let (wake, receiver) = crate::wake::Wake::channel();
        publish_displays(&current, initial.clone(), &wake);
        assert!(receiver.try_recv().is_err());
        let mut next = initial;
        next.push(monitor(-2560, 0, 2560, 1440, 1.5, false));
        publish_displays(&current, next.clone(), &wake);
        assert!(receiver.try_recv().is_ok());
        assert_eq!(*current.lock().unwrap(), next);
        publish_displays(&current, vec![], &wake);
        assert!(receiver.try_recv().is_err());
        assert_eq!(*current.lock().unwrap(), next);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn popup_configuration_removes_native_frame_from_client_coordinates() {
        use windows_sys::Win32::{
            Foundation::{POINT, RECT},
            Graphics::Gdi::ClientToScreen,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GWL_STYLE, GetClientRect, GetWindowLongPtrW,
                GetWindowRect, WS_OVERLAPPEDWINDOW, WS_POPUP,
            },
        };
        // A hidden standard window exercises Win32 frame recalculation without
        // opening the app, taking focus, drawing, or requiring a GPU device.
        unsafe {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                WS_OVERLAPPEDWINDOW,
                100,
                100,
                500,
                300,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!hwnd.is_null(), "CreateWindowExW failed");
            struct Owned(windows_sys::Win32::Foundation::HWND);
            impl Drop for Owned {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0);
                    }
                }
            }
            let _owned = Owned(hwnd);
            prepare_popup(hwnd);
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            assert_ne!(style & WS_POPUP as isize, 0);
            assert_eq!(style & WS_OVERLAPPEDWINDOW as isize, 0);
            let mut frame = RECT::default();
            let mut client = RECT::default();
            let mut origin = POINT::default();
            assert_ne!(GetWindowRect(hwnd, &mut frame), 0);
            assert_ne!(GetClientRect(hwnd, &mut client), 0);
            assert_ne!(ClientToScreen(hwnd, &mut origin), 0);
            assert_eq!((origin.x, origin.y), (frame.left, frame.top));
            assert_eq!(
                (client.right, client.bottom),
                (frame.right - frame.left, frame.bottom - frame.top)
            );
        }
    }

    #[test]
    fn windows_regions_include_client_offset_and_fractional_edge_pixels() {
        let bounds = Bounds::new(point(px(0.2), px(0.2)), size(px(100.4), px(50.4)));
        assert_eq!(native_region_rect(bounds, 1.5, (8, 0)), [8, 0, 159, 76]);
        assert_eq!(
            native_region_rect(
                Bounds::new(point(px(0.), px(0.)), size(px(472.), px(56.))),
                1.,
                (0, 0)
            ),
            [0, 0, 472, 56]
        );
    }

    #[test]
    fn physical_monitor_edges_are_unambiguous_at_negative_origins() {
        let left = monitor(-1920, -100, 1920, 1080, 1.5, false);
        let primary = monitor(0, 0, 1920, 1080, 1., true);
        assert!(physical_contains(&left, (-1, 0)));
        assert!(!physical_contains(&left, (0, 0)));
        assert!(physical_contains(&primary, (0, 0)));
    }

    #[test]
    fn windows_popout_uses_physical_monitor_before_converting_to_local_dips() {
        let displays = [
            monitor(0, 0, 1920, 1080, 1., true),
            monitor(1920, 0, 3840, 2160, 2., false),
        ];
        let toolbar = Bounds::new(point(px(1000.), px(50.)), size(px(472.), px(56.)));
        let (display, local) = windows_panel_placement(&displays, toolbar, 2.).unwrap();
        assert_eq!(display.key, "1920");
        assert_eq!(local, Bounds::new(point(px(40.), px(50.)), toolbar.size));
        // The old per-monitor logical comparison selected the primary here.
        assert!(
            displays[0]
                .logical_bounds(false)
                .contains(&toolbar.center())
        );
    }

    #[test]
    fn windows_popout_supports_negative_origins_and_fractional_scaling() {
        let displays = [
            monitor(0, 0, 1920, 1080, 1., true),
            monitor(-2560, -600, 2560, 1440, 1.5, false),
        ];
        let toolbar = Bounds::new(point(px(-1600.), px(-320.)), size(px(472.), px(56.)));
        let (display, local) = windows_panel_placement(&displays, toolbar, 1.5).unwrap();
        assert_eq!(display.key, "-2560");
        assert!((f32::from(local.origin.x) - 160. / 1.5).abs() < 0.001);
        assert_eq!(local.origin.y, px(80.));
        assert_eq!(local.size, toolbar.size);
    }
}
