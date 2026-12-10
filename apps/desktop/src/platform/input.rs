#[cfg(any(target_os = "windows", target_os = "linux"))]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// GPUI's portable input region currently only changes the Wayland surface.
/// Apply the equivalent native operation on X11 and Windows too.
#[cfg(any(target_os = "windows", test))]
#[allow(
    clippy::cast_possible_truncation,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
)]
pub(crate) fn native_region_rect(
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
    #[cfg(target_os = "macos")]
    super::macos::set_passthrough(window, regions.is_empty());
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    set_native_region(window, regions);
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional. Pixel extents are nonnegative; float-to-integer casts saturate at the native bounds."
)]
fn set_native_region(window: &gpui::Window, regions: &[gpui::Bounds<gpui::Pixels>]) {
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
#[allow(
    clippy::cast_possible_truncation,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
)]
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
#[cfg(any(target_os = "windows", target_os = "linux"))]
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
pub(crate) unsafe fn prepare_popup(hwnd: windows_sys::Win32::Foundation::HWND) {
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
            (&raw const border).cast(),
            u32::BITS / 8,
        );
        let corners = DWMWCP_DONOTROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corners).cast(),
            i32::BITS / 8,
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

#[cfg(target_os = "windows")]
pub fn set_visible(window: &gpui::Window, visible: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SW_HIDE, SW_SHOWNOACTIVATE, ShowWindowAsync,
    };

    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        let command = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        // SAFETY: GPUI owns the HWND and it remains valid for this call.
        unsafe { ShowWindowAsync(handle.hwnd.get() as _, command) };
    }
}
