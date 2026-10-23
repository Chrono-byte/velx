# Desktop architecture

- `src/model.rs`: tool, size, fade state, and pressure samples.
- `src/geometry.rs`: Rust shape paths, eraser geometry, and physical screenshot selection bounds.
- `src/engine.rs`: per-display ink, text, grouped erasure, clear, undo, redo, and expiry.
- `src/app.rs`: toolbar/ink-window coordination, asynchronous capture, text placement, settings, and persistence.
- `src/hotkeys.rs`: default shortcut bindings.
- `src/gnome.rs` and `gnome-extension/`: native GNOME Wayland bridge for authenticated window placement, monitor identities, and optional cursor coordinates.
- `src/portals.rs`: desktop-independent Wayland shortcut sessions, screenshot chooser, and compositor action IPC.
- `src/platform.rs`: replacement platform integration for monitor enumeration, physical positioning, cursor polling, toolbar stacking, and Windows DPI awareness.
- `src/render.rs`: the GPUI renderer for ink and text.

Tool sizing, text sizing, and fade timing are implemented in the model and view modules. The drawing engine remains separate from platform windowing and rendering.

## Verification evidence

The automated suite covers fast eraser sweeps, atomic undo across displays, cancellation, redo branching, expired ink, degenerate geometry, pressure and tool preservation through disk persistence, screenshot bounds at different DPI scales, simultaneous touch, text bounds, autosave during drawing, screenshot-worker failure, and native toolbar/overlay rendering in isolated GNOME sessions.

The live Linux test verifies an ARGB visual, initial click-through, Ctrl+Shift+3 drawing activation, nonzero drawing pixels, Ctrl+Shift+2 return to click-through, and toolbar stacking. It found and led to fixes for the root GL configuration's missing alpha channel and toolbar stacking under a reparenting window manager.

Linux formatting, Clippy with warnings denied, unit/integration tests, and Windows compilation/link checks are recorded in `VERIFICATION.md`. Real Windows desktop behavior is not established by a cross-compilation check.

## Native Wayland design

GNOME 50 does not expose the layer-shell protocol used by some other compositors. The Rust app creates native `xdg_toplevel` windows; a small GNOME Shell extension supplies compositor placement, monitor geometry, and optional pointer coordinates. Standard XDG desktop portals supply shortcuts and screenshots independently of GNOME. Rendering, drawing state, tools, persistence, and the toolbar remain in Rust. The companion targets GNOME 50's API, not a generic Wayland protocol.

The D-Bus peer's authenticated process ID is matched against native Wayland window credentials; X11 window PID properties are never accepted. The extension lease owns only compositor integration. Foreign callers cannot configure, close, or replace it. Monitor keys include physical connector/device identities. Topology changes update Rust's logical/physical geometry and cancel pending selections.

Portal shortcut sessions register stable action IDs and preferred triggers in XDG syntax. The desktop owns permission, conflict resolution, and binding changes. Rust filters shortcut signals by session, clears unavailable bindings after revocation/disconnect, and closes its session on shutdown or binding denial. A separate session-bus action interface supports compositor-defined keybindings, including Sway where the wlr portal backend has no Global Shortcuts interface. Screenshot area/window selection and coordinate handling belong to the desktop chooser; Rust decodes its local file URI and saves the returned image. No direct GNOME screenshot API remains in the companion.

Live testing found GNOME work-area constraints shifting overlays below the panel; compositor moves marked as user operations preserve the full monitor extent without fullscreen windows obscuring the desktop. It also found cached pointer picking retaining the old input region after a click-through change. The companion queues relayout for its own window actors to refresh picking. The native toolbar stays mapped and transparent in Ghost/capture modes so input-region transitions remain predictable; background portal events wake the UI directly.

`scripts/test-native-wayland.py` starts a private GNOME compositor using `--headless --no-x11`, injects input through its own Mutter RemoteDesktop session, and uses GNOME's independent screenshot service as the pixel oracle. It approves the real portal shortcut dialog and saves a region PNG through the desktop screenshot chooser, checking its pixels against the independent oracle. No production test-only drawing/input commands are added to the companion.

## Remaining parity work

This port is not a byte-for-byte or pixel-for-pixel replacement:

- Native Wayland uses GPUI layer surfaces on compositors advertising `zwlr_layer_shell_v1`, and the companion extension on GNOME 50. The layer shell path has protocol-test coverage but still needs live compositor verification; its toolbar placement, cursor highlighting, and fullscreen limitations are listed in the [guide](docs/guide.md#layer-shell). Native screenshots use desktop portals; X11/XWayland remains available explicitly.
- Ink smoothing, self-overlapping highlighter compositing, Windows pen/eraser-device behavior, and hardware pressure calibration need reference-device comparisons. The engine preserves simultaneous contact IDs and force samples, but the pinned GPUI-CE Linux/Windows backends do not currently deliver native touch or stylus force. The GPUI frontend uses mouse input with the engine's default pressure; native multitouch/pressure delivery needs backend work before claiming parity.
- Existing text can be erased but is not yet movable, resizable, or editable after saving. Cursor fading/trails, screenshot clipboard output, custom hotkey editing, tray menus, automatic startup, X11 display hot-plug reconciliation, localization, and settings migration are not ported.
- The Rust UI is a replacement toolbar using Lucide icons. It currently exposes 16 quick colors plus a custom color picker.
- Billing, account activation, advertising, telemetry, signing, and updater integration are not included.
- Mixed-DPI and multiple-display coordinates have explicit physical positioning and bounded region conversion, but broad hardware/compositor validation and a real Windows desktop run remain required.
- Native GNOME region screenshot saving is verified end to end. Clipboard workflows and real Windows capture still need validation.
