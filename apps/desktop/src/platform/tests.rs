// Platform behavior tests, run as unit tests of the single binary crate.

use super::input::native_region_rect;
#[cfg(target_os = "windows")]
use super::input::prepare_popup;
use super::*;
use gpui::{Bounds, point, px, size};

fn monitor(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f32,
    primary: bool,
) -> Display {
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
            CreateWindowExW, DestroyWindow, GWL_STYLE, GetClientRect,
            GetWindowLongPtrW, GetWindowRect, WS_OVERLAPPEDWINDOW, WS_POPUP,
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
    let bounds =
        Bounds::new(point(px(0.2), px(0.2)), size(px(100.4), px(50.4)));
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
    let toolbar =
        Bounds::new(point(px(1000.), px(50.)), size(px(472.), px(56.)));
    let (display, local) =
        windows_panel_placement(&displays, toolbar, 2.).unwrap();
    assert_eq!(display.key, "1920");
    assert_eq!(local, Bounds::new(point(px(40.), px(50.)), toolbar.size));
    // The old per-monitor logical comparison selected the primary here.
    assert!(displays[0].logical_bounds(false).contains(&toolbar.center()));
}

#[test]
fn windows_popout_supports_negative_origins_and_fractional_scaling() {
    let displays = [
        monitor(0, 0, 1920, 1080, 1., true),
        monitor(-2560, -600, 2560, 1440, 1.5, false),
    ];
    let toolbar =
        Bounds::new(point(px(-1600.), px(-320.)), size(px(472.), px(56.)));
    let (display, local) =
        windows_panel_placement(&displays, toolbar, 1.5).unwrap();
    assert_eq!(display.key, "-2560");
    assert!((f32::from(local.origin.x) - 160. / 1.5).abs() < 0.001);
    assert_eq!(local.origin.y, px(80.));
    assert_eq!(local.size, toolbar.size);
}
