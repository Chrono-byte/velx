// Test fixtures use small numeric ranges and assert exact geometry/cache state.
#![cfg_attr(
    test,
    allow(clippy::float_cmp, clippy::cast_precision_loss, clippy::unreachable)
)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod cache;
mod editor;
mod engine;
mod geometry;
mod model;

#[cfg(test)]
mod tests;

mod app;
#[cfg(target_os = "linux")]
mod gnome;
mod hotkeys;
#[cfg(target_os = "linux")]
mod layer_shell;
mod platform;
#[cfg(target_os = "linux")]
mod portals;
mod render;
mod wake;

fn main() {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            SetProcessDpiAwarenessContext,
        };
        // SAFETY: called once, before querying monitor bounds or creating windows.
        // A failure means the host/manifest has already set the process context.
        unsafe {
            SetProcessDpiAwarenessContext(
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            )
        };
        // The fallback HWND swap chain ignores alpha. This application requires
        // DirectComposition for a live transparent desktop. Only change this
        // process's environment, before starting any application threads.
        unsafe { std::env::remove_var("GPUI_DISABLE_DIRECT_COMPOSITION") };
    }
    let mut backend = platform::Backend::Auto;
    for arg in std::env::args().skip(1) {
        if arg == "--help" {
            println!(
                "Velx\nUsage: velx [--backend=auto|wayland|layer-shell|x11] [--action=pen|cursor|undo|ghost|...]\nNative Wayland uses layer shell where available, or the GNOME 50 Velx Wayland Companion."
            );
            return;
        }
        #[cfg(target_os = "linux")]
        if let Some(action) = arg.strip_prefix("--action=") {
            if let Err(error) = portals::activate(action) {
                eprintln!("{error}");
                std::process::exit(1);
            }
            return;
        }
        let result = arg
            .strip_prefix("--backend=")
            .ok_or_else(|| format!("Unknown argument: {arg}"))
            .and_then(platform::Backend::parse);
        match result {
            Ok(value) => backend = value,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
    }
    let (desktop, displays) = match platform::Desktop::connect(backend) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("Velx: {error}");
            std::process::exit(1);
        }
    };
    #[cfg(target_os = "linux")]
    if !desktop.is_wayland() {
        // GPUI selects Wayland by its environment. The command-line override
        // must select the same backend as the desktop integration.
        // SAFETY: no UI or worker threads have been started on the X11 path.
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
        }
    }
    app::run(desktop, displays);
}
