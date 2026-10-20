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

pub fn displays() -> Result<Vec<Display>, String> {
    let result: Result<Vec<_>, String> = xcap::Monitor::all()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|monitor| {
            let id = monitor.id().map_err(|e| e.to_string())?;
            let key = format!("{}-{id}", monitor.name().map_err(|e| e.to_string())?);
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
    let displays = result?;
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
    positioned: std::collections::HashSet<isize>,
}
#[cfg(target_os = "windows")]
impl Desktop {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            positioned: Default::default(),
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
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        };
        for display in displays {
            let name: Vec<u16> = display.title.encode_utf16().chain(Some(0)).collect();
            // SAFETY: null class and nul-terminated title meet FindWindowW's contract.
            let window = unsafe { FindWindowW(std::ptr::null(), name.as_ptr()) };
            if !window.is_null() && !self.positioned.contains(&(window as isize)) {
                // SAFETY: handle came from FindWindowW. No pointer parameters are retained.
                let success = unsafe {
                    SetWindowPos(
                        window,
                        HWND_TOPMOST,
                        display.x,
                        display.y,
                        display.width as i32,
                        display.height as i32,
                        SWP_NOACTIVATE,
                    )
                };
                if success != 0 {
                    self.positioned.insert(window as isize);
                }
            }
        }
        if let Ok(handle) = HasWindowHandle::window_handle(frame)
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            // SAFETY: GPUI owns this live HWND for the duration of this call.
            unsafe {
                SetWindowPos(
                    handle.hwnd.get() as _,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                )
            };
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Auto,
    X11,
    Wayland,
}
impl Backend {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "auto" => Ok(Self::Auto),
            "x11" => Ok(Self::X11),
            "wayland" => Ok(Self::Wayland),
            _ => Err(format!(
                "Unknown backend {value:?}; expected auto, wayland, or x11."
            )),
        }
    }
}

#[cfg(target_os = "linux")]
pub enum Desktop {
    X11(Box<X11Desktop>),
    Wayland(crate::gnome::GnomeDesktop),
}
#[cfg(target_os = "linux")]
impl Desktop {
    pub fn connect(backend: Backend) -> Result<(Self, Vec<Display>), String> {
        let wayland = backend == Backend::Wayland
            || (backend == Backend::Auto
                && (std::env::var_os("WAYLAND_DISPLAY").is_some()
                    || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland")));
        if wayland {
            let desktop = crate::gnome::GnomeDesktop::connect()?;
            let displays = desktop.displays();
            Ok((Self::Wayland(desktop), displays))
        } else {
            let desktop = X11Desktop::new()?;
            Ok((Self::X11(Box::new(desktop)), displays()?))
        }
    }
    pub fn is_wayland(&self) -> bool {
        matches!(self, Self::Wayland(_))
    }
    pub fn drain_events(&mut self) -> Result<(), String> {
        match self {
            Self::X11(_) => Ok(()),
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
        }
    }
    pub fn healthy(&self) -> bool {
        match self {
            Self::X11(_) => true,
            Self::Wayland(d) => d.healthy(),
        }
    }
    pub fn cursor(&self) -> Option<Point> {
        match self {
            Self::X11(d) => d.cursor(),
            Self::Wayland(d) => d.cursor(),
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
        Ok((Self::new()?, displays()?))
    }
    pub fn is_wayland(&self) -> bool {
        false
    }
    pub fn drain_events(&mut self) -> Result<(), String> {
        Ok(())
    }
    pub fn configure(
        &mut self,
        _ctx: &crate::wake::Wake,
        _halo: bool,
        _hide: bool,
        _passthrough: bool,
    ) {
    }
    pub fn current_displays(&self) -> Option<Vec<Display>> {
        None
    }
    pub fn healthy(&self) -> bool {
        true
    }
}

impl Desktop {
    pub fn refresh_toolbar(&mut self) {
        #[cfg(target_os = "linux")]
        if let Self::Wayland(desktop) = self {
            desktop.refresh_toolbar();
        }
    }
    pub fn toolbar_bounds(&self, window: &gpui::Window) -> Option<gpui::Bounds<gpui::Pixels>> {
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
            GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        };
        // SAFETY: GPUI owns a live HWND. Windows takes ownership of a successfully
        // applied region; failed region objects are released here.
        unsafe {
            let hwnd = handle.hwnd.get() as _;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let next = if regions.is_empty() {
                style | (WS_EX_TRANSPARENT | WS_EX_LAYERED) as isize
            } else {
                style & !((WS_EX_TRANSPARENT | WS_EX_LAYERED) as isize)
            };
            if next != style {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            }
            use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, SetWindowRgn};
            if let Some(bounds) = regions.first() {
                let scale = window.scale_factor();
                let region = CreateRectRgn(
                    (f32::from(bounds.left()) * scale) as i32,
                    (f32::from(bounds.top()) * scale) as i32,
                    (f32::from(bounds.right()) * scale) as i32,
                    (f32::from(bounds.bottom()) * scale) as i32,
                );
                if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
                    DeleteObject(region);
                }
            } else {
                SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            }
        }
    }
}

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
    #[cfg(target_os = "windows")]
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos,
        };
        let scale = window.scale_factor();
        // SAFETY: GPUI owns a live HWND, no pointers are retained.
        unsafe {
            SetWindowPos(
                handle.hwnd.get() as _,
                HWND_TOPMOST,
                (f32::from(origin.x) * scale) as i32,
                (f32::from(origin.y) * scale) as i32,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE,
            );
        }
    }
}

/// Use managed X11 dock windows so the window manager keeps them above
/// fullscreen clients and exposes them to monitor placement and recovery.
pub fn prepare_window(window: &gpui::Window) {
    #[cfg(target_os = "linux")]
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Xcb(handle) = handle.as_raw()
    {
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
    #[cfg(not(target_os = "linux"))]
    let _ = window;
}
