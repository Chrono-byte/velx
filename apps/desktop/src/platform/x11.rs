use crate::model::Point;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::Display;

#[cfg(target_os = "linux")]
pub struct X11Desktop {
    pub(crate) connection: x11rb::rust_connection::RustConnection,
    pub(crate) root: u32,
    pub(crate) name_atom: u32,
    pub(crate) clients_atom: u32,
    pub(crate) restack_atom: u32,
    pub(crate) positioned: std::collections::HashSet<u32>,
}
#[cfg(target_os = "linux")]
impl X11Desktop {
    pub fn new() -> Result<Self, String> {
        use x11rb::{connection::Connection, protocol::xproto::ConnectionExt};
        let (connection, screen) =
            x11rb::connect(None).map_err(|e| e.to_string())?;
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
        let p = self.connection.query_pointer(self.root).ok()?.reply().ok()?;
        Some(Point::new(p.root_x as f32, p.root_y as f32))
    }
    pub fn maintain(&mut self, frame: &gpui::Window, displays: &[Display]) {
        use x11rb::{
            connection::Connection,
            protocol::xproto::{
                AtomEnum, ClientMessageEvent, ConfigureWindowAux,
                ConnectionExt, EventMask, StackMode,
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
                    if let Ok(cookie) =
                        self.connection.configure_window(window, &values)
                        && cookie.check().is_ok()
                    {
                        self.positioned.insert(window);
                    }
                }
            }
        }
        if let Ok(handle) = HasWindowHandle::window_handle(frame) {
            let id = match handle.as_raw() {
                RawWindowHandle::Xlib(h) => u32::try_from(h.window).ok(),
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
                    EventMask::SUBSTRUCTURE_REDIRECT
                        | EventMask::SUBSTRUCTURE_NOTIFY,
                    request,
                );
                let _ = self.connection.configure_window(
                    id,
                    &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                );
            }
        }
        let _ = self.connection.flush();
    }
}
