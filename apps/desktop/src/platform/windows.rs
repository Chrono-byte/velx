use crate::model::Point;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{Backend, Display};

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
            displays: std::sync::Arc::new(std::sync::Mutex::new(super::displays()?)),
            watcher: None,
            toolbar_displays: Vec::new(),
        })
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "The drawing model uses f32 coordinates."
    )]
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
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Win32 placement takes integer pixels."
    )]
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
                    if !displays.iter().any(|d| super::physical_contains(d, center))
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
                    if let Ok(next) = super::displays() {
                        super::publish_displays(&current, next, &wake);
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
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }
    pub fn healthy(&self) -> bool {
        true
    }
}
