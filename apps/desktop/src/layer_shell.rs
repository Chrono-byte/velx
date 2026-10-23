//! Native GPUI surfaces using the protocol also used by gtk-layer-shell.
use crate::platform::Display;
use wayland_client::{
    Connection, Dispatch, QueueHandle, protocol::wl_registry,
};

#[derive(Default)]
struct Registry {
    supported: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for Registry {
    fn event(
        state: &mut Self,
        _: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            interface,
            ..
        } = event
            && interface == "zwlr_layer_shell_v1"
        {
            state.supported = true;
        }
    }
}

pub fn supported() -> Result<bool, String> {
    // Probe on a separate socket without consuming WAYLAND_SOCKET, which must
    // remain available for GPUI's rendering connection.
    let name = std::env::var_os("WAYLAND_DISPLAY")
        .map(std::path::PathBuf::from)
        .ok_or("Layer shell detection requires WAYLAND_DISPLAY.")?;
    let path = if name.is_absolute() {
        name
    } else {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or("Wayland requires an absolute XDG_RUNTIME_DIR.")?;
        runtime.join(name)
    };
    let socket =
        std::os::unix::net::UnixStream::connect(path).map_err(|e| {
            format!("Could not connect to the Wayland compositor: {e}")
        })?;
    let connection =
        Connection::from_socket(socket).map_err(|e| e.to_string())?;
    supported_on(&connection)
}

fn supported_on(connection: &Connection) -> Result<bool, String> {
    let mut queue = connection.new_event_queue();
    let _registry = connection.display().get_registry(&queue.handle(), ());
    let mut state = Registry::default();
    queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
    Ok(state.supported)
}

// Use GPUI's own output IDs: IDs from a second Wayland connection (or XWayland)
// cannot identify the wl_output objects used when creating GPUI layer surfaces.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional. Pixel extents are nonnegative; float-to-integer casts saturate at the native bounds."
)]
pub fn displays(cx: &gpui::App) -> Vec<Display> {
    let mut displays: Vec<_> = cx
        .displays()
        .into_iter()
        .filter_map(|display| {
            let id = u32::try_from(u64::from(display.id())).ok()?;
            let bounds = display.bounds();
            Some(Display {
                id,
                primary: false,
                key: format!(
                    "layer-{}",
                    display
                        .uuid()
                        .map_or_else(|_| id.to_string(), |id| id.to_string())
                ),
                title: format!("Monitor {id}"),
                x: f32::from(bounds.origin.x).round() as i32,
                y: f32::from(bounds.origin.y).round() as i32,
                width: f32::from(bounds.size.width).round() as u32,
                height: f32::from(bounds.size.height).round() as u32,
                // Boards use logical pixels. GPUI handles the buffer scale;
                // Wayland screenshots are delegated to the screenshot portal.
                scale: 1.,
            })
        })
        .filter(|d| d.width > 0 && d.height > 0)
        .collect();
    displays.sort_by(|a, b| a.key.cmp(&b.key));
    // Wayland has no portable primary-output concept. Keep selection stable.
    if let Some(display) = displays.first_mut() {
        display.primary = true;
    }
    displays
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::unix::net::UnixStream,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };
    use wayland_protocols_wlr::layer_shell::v1::server::zwlr_layer_shell_v1::ZwlrLayerShellV1;
    use wayland_server::{
        Client, DataInit, DisplayHandle, GlobalDispatch, New,
    };

    struct Compositor;
    impl GlobalDispatch<ZwlrLayerShellV1, ()> for Compositor {
        fn bind(
            _: &mut Self,
            _: &DisplayHandle,
            _: &Client,
            _: New<ZwlrLayerShellV1>,
            _: &(),
            _: &mut DataInit<'_, Self>,
        ) {
            panic!("capability discovery must not bind the layer shell global");
        }
    }

    #[test]
    fn detects_supported_and_unsupported_compositors_over_the_wayland_registry()
    {
        for advertised in [false, true] {
            let mut display =
                wayland_server::Display::<Compositor>::new().unwrap();
            let mut handle = display.handle();
            if advertised {
                handle.create_global::<Compositor, ZwlrLayerShellV1, _>(1, ());
            }
            let (client, server) = UnixStream::pair().unwrap();
            let _client = handle.insert_client(server, Arc::new(())).unwrap();
            let done = Arc::new(AtomicBool::new(false));
            let stopped = done.clone();
            let server = std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(3);
                while !stopped.load(Ordering::Relaxed)
                    && Instant::now() < deadline
                {
                    display.dispatch_clients(&mut Compositor).unwrap();
                    display.flush_clients().unwrap();
                    std::thread::sleep(Duration::from_millis(1));
                }
            });
            let connection = Connection::from_socket(client).unwrap();
            let result = supported_on(&connection);
            done.store(true, Ordering::Relaxed);
            server.join().unwrap();
            assert_eq!(result.unwrap(), advertised);
        }
    }

    #[test]
    fn a_disconnected_compositor_is_an_error_not_an_unsupported_protocol() {
        let (client, server) = UnixStream::pair().unwrap();
        let connection = Connection::from_socket(client).unwrap();
        drop(server);
        assert!(supported_on(&connection).is_err());
    }
}
