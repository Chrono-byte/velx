# GPUI-CE port evaluation

Evaluated 2026-10-15. “gpu-ce” is interpreted as [GPUI-CE](https://github.com/gpui-ce/gpui-ce), the community edition of GPUI.

## Recommendation

A port is technically plausible. Start with a small overlay feasibility spike before committing to a full migration. GPUI-CE is attractive for a retained UI and explicit custom drawing, but desktop annotation depends on platform behavior that its portable API does not fully supply. There is no measured performance reason to migrate yet: this application already renders through egui/eframe's GPU-backed Glow/OpenGL backend (`Cargo.toml`).

If the goal is better ink latency, first measure input-to-present latency, stroke geometry generation, and idle rendering in the existing application. If the goal is adopting GPUI-CE for UI development, the migration can be justified separately, subject to the platform gates below.

This is a source-based evaluation, not a compiled or runtime-tested GPUI-CE prototype.

## Evidence baseline

Inspected upstream commit [`d52f747a7c4dd15fc0398047a491b7e5a49e578b`](https://github.com/gpui-ce/gpui-ce/tree/d52f747a7c4dd15fc0398047a491b7e5a49e578b), dated 2026-10-14, and the published [0.2.2 crate source](https://docs.rs/crate/gpui-ce/0.2.2/source/). Do not assume those expose identical APIs. The published package records commit `99109e3a77ddadbcb46cba8567e779a651600608` with a dirty working tree in its VCS metadata.

Upstream keeps its manifest version at 0.2.2 while developing alpha snapshots; the manifest alone does not identify a release. Pin an exact verified release or Git revision for a spike. See the [release procedure](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/docs/releasing.md). Current main requires Rust 1.95, versus this repository's declared 1.88; this is a minimum-version policy change even though the locally documented toolchain is newer. See [upstream Cargo.toml](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui/Cargo.toml).

## What can be reused

- `src/model.rs`, `src/geometry.rs`, and `src/engine.rs` have no egui, eframe, or winit references. Reuse tool settings, pressure samples, geometry, grouped undo/redo, expiry, serialization, and behavior tests.
- `src/gnome.rs` implements D-Bus communication independently of egui. Preserve the authenticated companion session, capture, monitor identities, shortcuts, and failure handling.
- `src/hotkeys.rs` and the screenshot worker/capture logic can largely survive; their delivery into the new application's event loop needs adaptation.
- Existing PNG artwork can be reused. Its egui texture/widget plumbing cannot.

`src/app.rs`, `src/app/toolbar.rs`, `src/app/icons.rs`, `src/render.rs`, and `src/main.rs` contain approximately 2,300 lines of framework-facing code. This describes the affected surface, not an estimate that every line must be rewritten. `src/platform.rs` mixes reusable desktop integration with `eframe::Frame` handles and requires a new boundary.

## Platform and rendering findings

### Transparency and click-through

GPUI-CE exposes transparent backgrounds, raw native window handles, and `Window::set_input_region`. The latter explicitly documents `Some(&[])` for click-through and `None` for restoring input. Its implementation is Wayland-specific: the platform trait defaults to a no-op, Wayland overrides it, and the inspected X11 and Windows implementations do not. Consequently, a portable call does not establish click-through on all supported platforms. Use X11 Shape input regions and a verified Win32 click-through implementation via native handles, or contribute backend support upstream.

Sources: [window API](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui/src/window.rs), [platform trait and options](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui/src/platform.rs), [Wayland implementation](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_linux/src/linux/wayland/window.rs), [X11 implementation](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_linux/src/linux/x11/window.rs), [Windows implementation](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_windows/src/window.rs).

### Placement, stacking, and compositor support

The framework owns its own windowing/event loop; it is not a replacement painter that can simply be installed in the existing winit/eframe loop. Create a GPUI application with shared state and explicit toolbar/overlay windows. The Windows popup path sets `WS_EX_TOPMOST`; window-kind semantics still need testing for desktop overlays on each backend.

GPUI-CE includes Wayland layer-shell windows with overlay layers, anchors, and keyboard-interactivity options. This is a useful starting point for future compositor integrations, not automatic KDE/Sway/Hyprland support for the whole app: global shortcuts, capture, monitor identity, and recovery still need implementations. Unsupported layer-shell produces an explicit error. See [layer-shell options](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui/src/platform/layer_shell.rs) and [platform construction](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_platform/src/gpui_platform.rs).

For this repository's GNOME backend, retain ordinary native Wayland toplevels and the companion described in `PORTING.md`. Preserve exact window titles and process identity so the companion recognizes them. Recheck GNOME's input-region picking refresh, full-monitor positioning, Ghost restoration, and safe companion disconnect. A toolkit change does not remove those compositor constraints.

### Ink and text

GPUI supplies `canvas`, custom elements, filled/stroked paths, and text rendering. Port shapes and text to those primitives. Pressure-varying pen widths need a filled outline or custom mesh/rendering path; a single constant-width stroke is insufficient. Highlighter overlap, caps, antialiasing, fading, and text eraser bounds require pixel/behavior comparisons. See the [custom drawing example](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui/examples/learn/custom_drawing.rs).

Cache completed stroke geometry and invalidate affected windows when state changes. GPUI offers an opportunity to reduce work, but this can also be implemented with the current framework. Do not assume renderer replacement fixes existing smoothing or self-overlap parity gaps documented in `PORTING.md`.

### Touch, stylus, and pressure

Both the published core and main expose touch identifiers/phases/optional force. This is not evidence of working native device delivery. The inspected Linux and Windows backend crates contain no `TouchEvent`/`PlatformInput::Touch` producers or native `wl_touch`/tablet/`WM_POINTER`/`WM_TOUCH` handling. The core touch documentation also carries an implementation-pending dispatch note. Trackpad `MousePressureEvent` is not proof of stylus pressure support.

Treat preservation of current simultaneous-touch and force handling as a blocker until demonstrated, with possible backend work. Hardware stylus calibration was already unverified in the current app; do not count it as established behavior to preserve. See [input types](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui/src/interactive.rs), [Linux backend source](https://github.com/gpui-ce/gpui-ce/tree/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_linux/src), and [Windows backend source](https://github.com/gpui-ce/gpui-ce/tree/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_windows/src).

### Persistence and packaging

Replace eframe storage with an explicit application-data path, load/save scheduling, and atomic writes while keeping the current serialized document/settings format. Replace egui repaint-driven desktop polling with application tasks that continue while windows are hidden. Preserve capture synchronization so the saved screenshot excludes toolbar/selection UI.

Recheck graphics requirements, native dependencies, and distribution tooling. Upstream main uses its WGPU renderer on Linux and documents MSVC for Windows. This repository's working GNU cross-link checks do not establish GPUI-CE GNU compatibility. See [Linux features/dependencies](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_linux/Cargo.toml) and [setup guide](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/SETUP.md).

## Proposed migration and decision gates

1. Build a separate experimental GPUI frontend sharing the existing engine. Start with one toolbar window and one transparent overlay, mouse pen, and Cursor mode. Keep the working frontend available.
2. On GNOME, prove native operation with XWayland disabled, exact placement, click-through over a native application, shortcuts while unfocused, Ghost restoration, screenshot capture, and harmless companion removal. Adapt the existing isolated test runner rather than relying on visual inspection.
3. Prove X11 input-region switching/stacking and real Windows transparency, focus behavior, click-through, and recovery. Include multiple displays, fractional scale, and negative origins. Implement the native adapters these require.
4. Prove touch/pressure delivery or explicitly scope and resolve the missing backend work before claiming parity. Preserve simultaneous contact IDs and cancellation behavior.
5. Only then port remaining controls, pressure geometry, text entry, fading, backgrounds, persistence, and capture flow. Retain engine/oracle tests; replace framework-bound UI tests and rerun pixel checks.
6. Compare input-to-present latency, CPU use at idle and during drawing/fading, GPU memory, and capture correctness against the existing frontend under identical workloads. Set acceptable regressions before choosing a default.

Planning estimate, not a measured commitment: roughly 2–4 engineering days for a GNOME/mouse feasibility spike; 2–4 weeks for a usable GNOME frontend if the spike succeeds; 4–8+ weeks total for Linux/Windows parity and validation. Native touch/stylus work or upstream renderer issues can extend that substantially. Estimates assume one engineer familiar with Rust and access to real target desktops.

Prefer a full GPUI frontend sharing the engine over permanently combining a GPUI toolbar with eframe overlays: two event loops and window ownership models add coordination and focus complexity. A partial migration is only worth retaining if its UI benefit outweighs that cost.

## Repository validation

No runtime code or dependencies were changed for this evaluation. Existing checks passed: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --all-targets --locked` (27 passed; one live X11 test ignored), and `cargo check --all-targets --locked --target x86_64-pc-windows-gnu`. No development server, standalone build, live desktop test, or GPUI compilation was run. These checks validate the existing app, not the proposed migration.
