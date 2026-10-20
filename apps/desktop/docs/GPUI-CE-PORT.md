# GPUI-CE frontend

The desktop frontend uses GPUI-CE at revision `d52f747a7c4dd15fc0398047a491b7e5a49e578b`, including its platform and editable-text crates. Rust 1.95 is the minimum supported toolchain. This supersedes the proposed migration in [the feasibility evaluation](GPUI-CE-EVALUATION.md).

`src/app.rs` shares an application entity between a toolbar with compact popouts and one transparent ink window per display. Worker notifications feed a coalescing channel into a GPUI foreground task; fades and captures schedule their own deadlines. The task continues while the toolbar is transparent for Ghost or captures. Application state is explicit and independent of view lifetime.

Pointer is a tool alongside Pen, Highlighter, Shapes, and Eraser. Selecting an annotation tool accepts drawing input immediately; selecting Pointer passes input to other applications. There is no separate Draw mode switch. Existing action IDs and serialized tool variants stay compatible.

`src/render.rs` caches completed GPUI paths, derives pressure-aware pen outlines from the existing geometry, and shapes text using the same font and size used for its eraser bounds. Active strokes begin fading when committed. The drawing engine, undo groups, pressure samples, and saved drawing format remain shared with the existing behavior tests.

## Desktop integration

The GNOME companion and its protocol are unchanged. Native ink windows retain the companion's authenticated PID and title convention, and declare full-monitor minimum sizes so GNOME does not constrain them to the work area. Popouts use per-control dimensions inside GPUI's anchored layout, which handles edge fitting and flipping. A transparent control surface hosts the popout; only the visible controls receive input. Oversized contents scroll. Wayland uses the existing authenticated ink-window title convention and reads the existing Status method when a popout opens to locate the toolbar. X11 uses an undecorated popup window; Windows clips the control surface to the popout region. The companion source and protocol stay unchanged.

GPUI's Wayland input-region API handles click-through on native surfaces. X11 uses Shape input regions and managed dock windows, preserving window-manager placement and stacking. Windows uses native layered/transparent styles and topmost placement. Windows runtime transparency and hardware behavior still require validation on Windows; cross-target checking alone cannot establish them.

The [native GNOME test](../scripts/test-native-wayland.py) exercises one or two private monitors, actual portal shortcuts and captures, drawing pixels, Pointer-to-Pen selection, fading, Ghost restoration, and safe companion removal. The [headless X11 runner](../scripts/test-headless-x11.py) uses Xvfb, Openbox, and xcompmgr to exercise ARGB windows, input regions, shortcuts, drawing pixels, and stacking. It runs in CI without interacting with the live desktop.

## Persistence

The application keeps its existing `org.epicpen.EpicPen` data directory and `epic-pen-rust-v1` JSON payload format. When `state.json` is absent, it imports that payload from eframe's `app.ron`. The legacy file is never modified. JSON writes use an adjacent temporary file, flush and sync its contents, then atomically replace the destination. Autosave snapshots do not commit or discard active strokes. Only committed permanent marks are saved, when enabled.

## Input scope

This port targets mouse input. The pinned GPUI-CE Linux and Windows backends do not deliver native multitouch or stylus force. The engine retains contact IDs and pressure geometry, with behavior tests, but these are not claims of native device support. Native touch delivery would require separate backend work.
