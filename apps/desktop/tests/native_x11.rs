// Test fixtures use small numeric ranges and assert exact geometry/cache state.
#![cfg_attr(
    test,
    allow(clippy::float_cmp, clippy::cast_precision_loss, clippy::unreachable)
)]
#![cfg(target_os = "linux")]
use std::{
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use x11rb::{
    CURRENT_TIME, NONE,
    connection::Connection,
    protocol::{
        shape::{ConnectionExt as _, SK},
        xproto::{self, AtomEnum, ConnectionExt as _, InputFocus, MapState},
        xtest::ConnectionExt as _,
    },
};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct InputGuard<'a> {
    connection: &'a x11rb::rust_connection::RustConnection,
    root: u32,
    x: i16,
    y: i16,
    focus: u32,
    keys: Vec<u8>,
}
impl Drop for InputGuard<'_> {
    fn drop(&mut self) {
        for key in &self.keys {
            let _ =
                self.connection
                    .xtest_fake_input(xproto::KEY_RELEASE_EVENT, *key, 0, NONE, 0, 0, 0);
        }
        let _ = self
            .connection
            .warp_pointer(NONE, self.root, 0, 0, 0, 0, self.x, self.y);
        let _ = self
            .connection
            .set_input_focus(InputFocus::PARENT, self.focus, CURRENT_TIME);
        let _ = self.connection.flush();
    }
}
fn wait_for<T>(label: &str, mut predicate: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = predicate() {
            return value;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "native condition timed out: {label}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "Starts the app on a live X11/XWayland desktop and briefly exercises keyboard input"]
#[allow(
    clippy::too_many_lines,
    reason = "Keep the live X11 scenario and its cleanup in one test so resource lifetimes remain visible."
)]
fn overlay_clickthrough_hotkeys_stacking_and_drawing() {
    let (connection, screen) = x11rb::connect(None).unwrap();
    let root = connection.setup().roots[screen].root;
    let pointer = connection.query_pointer(root).unwrap().reply().unwrap();
    let focus = connection.get_input_focus().unwrap().reply().unwrap().focus;
    let setup = connection.setup();
    let keys = connection
        .get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1)
        .unwrap()
        .reply()
        .unwrap();
    let keycode = |symbol: u32| {
        keys.keysyms
            .chunks(keys.keysyms_per_keycode as usize)
            .position(|row| row.contains(&symbol))
            .and_then(|i| u8::try_from(i).ok())
            .and_then(|i| setup.min_keycode.checked_add(i))
            .unwrap()
    };
    let control = keycode(0xffe3);
    let shift = keycode(0xffe1);
    let three = keycode(b'3' as u32);
    let two = keycode(b'2' as u32);
    let _input = InputGuard {
        connection: &connection,
        root,
        x: pointer.root_x,
        y: pointer.root_y,
        focus,
        keys: vec![control, shift, three, two],
    };
    let folder = tempfile::tempdir().unwrap();
    let log = std::fs::File::create(folder.path().join("app.log")).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_velx"))
        .arg("--backend=x11")
        .env("XDG_DATA_HOME", folder.path())
        .env("XDG_CONFIG_HOME", folder.path())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()
        .unwrap();
    let mut app = Running(child);
    let app_pid = app.0.id();
    let name_atom = connection
        .intern_atom(false, b"_NET_WM_NAME")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let clients = connection
        .intern_atom(false, b"_NET_CLIENT_LIST")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let list = || {
        connection
            .get_property(false, root, clients, AtomEnum::WINDOW, 0, 4096)
            .ok()?
            .reply()
            .ok()?
            .value32()
            .map(Iterator::collect::<Vec<_>>)
    };
    let pid_atom = connection
        .intern_atom(false, b"_NET_WM_PID")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let windows = || {
        let mut windows = list().unwrap_or_default();
        windows.extend(
            connection
                .query_tree(root)
                .unwrap()
                .reply()
                .unwrap()
                .children,
        );
        windows.sort_unstable();
        windows.dedup();
        windows
            .into_iter()
            .filter(|&window| {
                let properties = || {
                    let pid = connection
                        .get_property(false, window, pid_atom, AtomEnum::CARDINAL, 0, 1)
                        .ok()?
                        .reply()
                        .ok()?
                        .value32()?
                        .next()?;
                    let title = connection
                        .get_property(false, window, name_atom, AtomEnum::ANY, 0, 1024)
                        .ok()?
                        .reply()
                        .ok()?
                        .value;
                    Some(pid == app_pid && title.starts_with(b"epw-"))
                };
                properties().unwrap_or(false)
            })
            .collect::<Vec<_>>()
    };
    let screen_height = setup.roots[screen].height_in_pixels;
    let (toolbar, overlay) = wait_for("application windows", || {
        if let Some(exit) = app.0.try_wait().unwrap() {
            panic!(
                "app exited {exit}: {}",
                std::fs::read_to_string(folder.path().join("app.log")).unwrap()
            );
        }
        let mut toolbar = None;
        let mut overlay = None;
        for window in windows() {
            let height = connection.get_geometry(window).ok()?.reply().ok()?.height;
            if height == screen_height {
                overlay = Some(window);
            } else {
                toolbar = Some(window);
            }
        }
        Some((toolbar?, overlay?))
    });
    wait_for("overlay visible", || {
        (connection
            .get_window_attributes(overlay)
            .ok()?
            .reply()
            .ok()?
            .map_state
            == MapState::VIEWABLE)
            .then_some(())
    });
    let empty = || {
        connection
            .shape_get_rectangles(overlay, SK::INPUT)
            .unwrap()
            .reply()
            .unwrap()
            .rectangles
            .is_empty()
    };
    wait_for("initial click-through", || empty().then_some(()));
    let toolbar_origin = connection
        .translate_coordinates(toolbar, root, 0, 0)
        .unwrap()
        .reply()
        .unwrap();
    let click_toolbar = |x, y| {
        connection
            .xtest_fake_input(
                xproto::MOTION_NOTIFY_EVENT,
                0,
                0,
                root,
                toolbar_origin.dst_x + x,
                toolbar_origin.dst_y + y,
                0,
            )
            .unwrap();
        connection
            .xtest_fake_input(xproto::BUTTON_PRESS_EVENT, 1, 0, NONE, 0, 0, 0)
            .unwrap();
        connection
            .xtest_fake_input(xproto::BUTTON_RELEASE_EVENT, 1, 0, NONE, 0, 0, 0)
            .unwrap();
        connection.flush().unwrap();
    };
    let panel_window = || {
        windows()
            .into_iter()
            .find(|&window| window != toolbar && window != overlay)
    };
    click_toolbar(318, 28);
    wait_for("compact popout directly below toolbar", || {
        let panel = panel_window()?;
        let rects = connection
            .shape_get_rectangles(panel, SK::INPUT)
            .ok()?
            .reply()
            .ok()?
            .rectangles;
        let origin = connection
            .translate_coordinates(panel, root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        (rects.len() == 1
            && rects[0].width == 352
            && rects[0].height == 88
            && origin.dst_x + rects[0].x == toolbar_origin.dst_x
            && origin.dst_y + rects[0].y == toolbar_origin.dst_y + 64)
            .then_some(())
    });
    click_toolbar(180, 122);
    wait_for("size selection closes popout", || {
        let empty = panel_window().is_none_or(|panel| {
            connection
                .shape_get_rectangles(panel, SK::INPUT)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .is_some_and(|reply| reply.rectangles.is_empty())
        });
        empty.then_some(())
    });
    let depth = connection
        .get_geometry(overlay)
        .unwrap()
        .reply()
        .unwrap()
        .depth;
    assert_eq!(depth, 32, "overlay requires an ARGB visual");
    wait_for("toolbar focused", || {
        connection
            .set_input_focus(InputFocus::PARENT, toolbar, CURRENT_TIME)
            .ok()?
            .check()
            .ok()?;
        connection.flush().ok()?;
        (connection.get_input_focus().ok()?.reply().ok()?.focus == toolbar).then_some(())
    });
    thread::sleep(Duration::from_millis(100));
    let shortcut = |key| {
        for key in [control, shift, key] {
            connection
                .xtest_fake_input(xproto::KEY_PRESS_EVENT, key, 0, NONE, 0, 0, 0)
                .unwrap();
        }
        for key in [key, shift, control] {
            connection
                .xtest_fake_input(xproto::KEY_RELEASE_EVENT, key, 0, NONE, 0, 0, 0)
                .unwrap();
        }
        connection.flush().unwrap();
    };
    shortcut(three);
    wait_for("pen shortcut", || (!empty()).then_some(()));
    let geometry = connection.get_geometry(overlay).unwrap().reply().unwrap();
    let origin = connection
        .translate_coordinates(overlay, root, 0, 0)
        .unwrap()
        .reply()
        .unwrap();
    connection
        .set_input_focus(InputFocus::PARENT, overlay, CURRENT_TIME)
        .unwrap();
    connection.flush().unwrap();
    wait_for("overlay focused", || {
        (connection.get_input_focus().ok()?.reply().ok()?.focus == overlay).then_some(())
    });
    thread::sleep(Duration::from_millis(100));
    let start = (
        origin.dst_x + geometry.width.min(400) as i16,
        origin.dst_y + geometry.height.min(500) as i16,
    );
    connection
        .xtest_fake_input(xproto::MOTION_NOTIFY_EVENT, 0, 0, root, start.0, start.1, 0)
        .unwrap();
    connection
        .xtest_fake_input(xproto::BUTTON_PRESS_EVENT, 1, 0, NONE, 0, 0, 0)
        .unwrap();
    connection.flush().unwrap();
    thread::sleep(Duration::from_millis(40));
    for i in 1..20 {
        connection
            .xtest_fake_input(
                xproto::MOTION_NOTIFY_EVENT,
                0,
                0,
                root,
                start.0 + i * 3,
                start.1 + i * 2,
                0,
            )
            .unwrap();
        connection.flush().unwrap();
        thread::sleep(Duration::from_millis(10));
    }
    connection
        .xtest_fake_input(xproto::BUTTON_RELEASE_EVENT, 1, 0, NONE, 0, 0, 0)
        .unwrap();
    connection.flush().unwrap();
    thread::sleep(Duration::from_millis(250));
    let image = connection
        .get_image(
            xproto::ImageFormat::Z_PIXMAP,
            overlay,
            (start.0 - origin.dst_x).max(0),
            (start.1 - origin.dst_y).max(0),
            80,
            80,
            u32::MAX,
        )
        .unwrap()
        .reply()
        .unwrap();
    assert!(
        image.data.iter().any(|v| *v != 0),
        "drawing should produce visible pixels: {}",
        std::fs::read_to_string(folder.path().join("app.log")).unwrap()
    );
    shortcut(two);
    wait_for("cursor shortcut", || empty().then_some(()));
    let stacking = connection
        .intern_atom(false, b"_NET_CLIENT_LIST_STACKING")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    wait_for("toolbar stacking", || {
        let reply = connection
            .get_property(false, root, stacking, AtomEnum::WINDOW, 0, 4096)
            .unwrap()
            .reply()
            .unwrap();
        let stack: Vec<_> = reply.value32().unwrap().collect();
        (stack.iter().position(|w| *w == toolbar) > stack.iter().position(|w| *w == overlay))
            .then_some(())
    });
    println!(
        "Verified live ARGB overlay, click-through, tool hotkeys, drawing pixels, toolbar stacking, and return to cursor."
    );
    if let Some(folder) = std::env::var_os("EPIC_PEN_ARTIFACT_DIR") {
        let geometry = connection.get_geometry(toolbar).unwrap().reply().unwrap();
        let data = connection
            .get_image(
                xproto::ImageFormat::Z_PIXMAP,
                toolbar,
                0,
                0,
                geometry.width,
                geometry.height,
                u32::MAX,
            )
            .unwrap()
            .reply()
            .unwrap()
            .data;
        let mut image =
            image::RgbaImage::from_raw(geometry.width.into(), geometry.height.into(), data)
                .unwrap();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
            pixel.0[3] = 255;
        }
        std::fs::create_dir_all(&folder).unwrap();
        image
            .save(std::path::Path::new(&folder).join("toolbar-linux.png"))
            .unwrap();
    }
}
