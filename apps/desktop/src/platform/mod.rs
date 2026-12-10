mod input;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
mod policy;
#[cfg(test)]
mod tests;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

pub use input::input_region;
#[cfg(target_os = "linux")]
pub use input::move_panel;
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub use input::prepare_window;
#[cfg(target_os = "windows")]
pub use input::set_visible;
#[cfg(target_os = "macos")]
pub use macos::Desktop;
pub use policy::WindowPolicy;
#[cfg(target_os = "linux")]
pub use policy::WindowRole;
#[cfg(target_os = "windows")]
pub use windows::{Desktop, place_overlay};
#[cfg(target_os = "linux")]
pub use x11::X11Desktop;

#[cfg(target_os = "linux")]
use crate::model::Point;
#[cfg(target_os = "linux")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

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

impl Display {
    pub fn origin_scale(&self, wayland: bool) -> f32 {
        if wayland || cfg!(target_os = "macos") {
            1.
        } else {
            self.scale
        }
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "Logical pixel coordinates and text layout use f32; subpixel rounding is intentional."
    )]
    pub fn logical_bounds(&self, wayland: bool) -> gpui::Bounds<gpui::Pixels> {
        let origin_scale = self.origin_scale(wayland);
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
    let mut current = current
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *current != next {
        *current = next;
        wake.request_repaint();
    }
}

// Compare monitor positions in physical pixels first. Dividing each monitor's
// origin by its own scale can make mixed-DPI desktop rectangles overlap.
#[cfg(any(target_os = "windows", test))]
#[allow(
    clippy::cast_precision_loss,
    reason = "GPUI uses f32 coordinates for positioning windows."
)]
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

#[cfg(not(target_os = "macos"))]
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
    #[allow(
        clippy::cast_precision_loss,
        reason = "Logical pixel coordinates and text layout use f32; subpixel rounding is intentional."
    )]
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
        #[cfg(target_os = "macos")]
        return macos::window_bounds(window);
        #[cfg(not(target_os = "macos"))]
        Some(window.bounds())
    }
}

pub enum CaptureSource {
    #[cfg(not(target_os = "macos"))]
    Monitor(u32),
    #[cfg(target_os = "macos")]
    MacDisplay { id: u32, width: u32, height: u32 },
    #[cfg(target_os = "linux")]
    Portal,
}
impl CaptureSource {
    pub fn monitor(display: &Display) -> Self {
        #[cfg(target_os = "macos")]
        return Self::MacDisplay {
            id: display.id,
            width: display.width,
            height: display.height,
        };
        #[cfg(not(target_os = "macos"))]
        Self::Monitor(display.id)
    }

    pub fn capture(self, region: Option<[u32; 4]>) -> Result<image::RgbaImage, String> {
        let image = match self {
            #[cfg(not(target_os = "macos"))]
            Self::Monitor(id) => xcap::Monitor::all()
                .map_err(|e| e.to_string())?
                .into_iter()
                .find(|m| m.id().ok() == Some(id))
                .ok_or("The selected display was disconnected.")?
                .capture_image()
                .map_err(|e| e.to_string())?,
            #[cfg(target_os = "macos")]
            Self::MacDisplay { id, width, height } => macos::capture(id, width, height)?,
            #[cfg(target_os = "linux")]
            Self::Portal => return crate::portals::capture(),
        };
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
        CaptureSource::monitor(display)
    }
}
