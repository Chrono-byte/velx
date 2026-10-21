# Porting record

## Source and extraction

The reference binaries are unmodified downloads.

Downloaded version: **3.12.226.0**, identified from the PE version resources and embedded build metadata. Download hashes, URLs, and assembly hashes are in `reference/source-manifest.json`.

`reference/EpicPenSetup.exe` is the official .NET web installer downloaded from `https://distribution.epicpencdn.com/win`. Its recovered `EpicPenWebInstaller.Utils.GetInstallerAssemblyDownloadURL` identifies the standalone download endpoint:

```text
https://distribution.epicpen.com/win/x64/stable/standalone?client=webInstaller&clientVersion=3.12.226.0

```

The standalone installer is Inno Setup 7.0.0.3. It was extracted without execution using the `inno` Rust crate, including the crate's decompression/checksum verification. The resulting executable is a .NET single-file bundle v6 containing 488 files. `scripts/unbundle.py` recovers these using Microsoft's bundle format:

- [https://github.com/dotnet/runtime/blob/main/src/installer/managed/Microsoft.NET.HostModel/Bundle/Manifest.cs](https://github.com/dotnet/runtime/blob/main/src/installer/managed/Microsoft.NET.HostModel/Bundle/Manifest.cs)
- [https://github.com/dotnet/runtime/blob/main/src/installer/managed/Microsoft.NET.HostModel/Bundle/FileEntry.cs](https://github.com/dotnet/runtime/blob/main/src/installer/managed/Microsoft.NET.HostModel/Bundle/FileEntry.cs)

ILSpy recovered C# representations of the application's F# code. ILSpy 9 encountered a stack overflow in the large settings/view-model types. Re-running those assemblies with ILSpy 11.1.0.9782 and the complete reference directory recovered them successfully. Decompiled output is an analysis reference, not a buildable replacement for the original F# project.

## Rust translations

- `src/model.rs`: source `EpicPen.Core` size curves, `InkWindow.Utils` fading durations, tool/size/fade state, and pressure samples.
- `src/geometry.rs`: source `ShapesSurface.calculateArrowLineEnds`, plus Rust shape paths, eraser geometry, and physical screenshot selection bounds.
- `src/engine.rs`: source concepts from `EpicPen.InkCanvas` and `EpicPen.InkWindow.UndoState`; per-display ink, text, grouped erasure, clear, undo, redo, and expiry.
- `src/app.rs`: source toolbar/ink-window coordination concepts, translated to egui; asynchronous capture, text placement, settings, and persistence.
- `src/hotkeys.rs`: bindings from the recovered `<StartupCode$epicpen>.$MainApp` default-settings initialization.
- `src/gnome.rs` and `gnome-extension/`: native GNOME Wayland bridge for authenticated window placement, monitor identities, and optional cursor coordinates.
- `src/portals.rs`: desktop-independent Wayland shortcut sessions, screenshot chooser, and compositor action IPC.
- `src/platform.rs`: replacement platform integration for monitor enumeration, physical positioning, cursor polling, toolbar stacking, and Windows DPI awareness.
- `src/render.rs`: an egui renderer replacing WPF's ink renderer.

The current source uses `penSizeToFloat2` (0.605 exponent coefficient) for ink and shapes. The older `penSizeToFloat` curve (0.805) is preserved. Text sizing follows `TextSurface.sizeToNum * 30`. Fade hold/duration pairs are 1/0.8, 2/1, 5/1.5, and 10/2 seconds.

## Verification evidence

`scripts/oracle` loads the recovered vendor assemblies and directly invokes their brush-width, fading-duration, and arrowhead methods. Its original output remains in `reference/oracle.json` as provenance. Exact vendor widths, arrowheads, and fade timings are no longer enforced by the test suite.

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
- WPF ink smoothing, self-overlapping highlighter compositing, Windows pen/eraser-device behavior, and hardware pressure calibration need reference-device comparisons. The engine preserves simultaneous contact IDs and force samples, but the pinned GPUI-CE Linux/Windows backends do not currently deliver native touch or stylus force. The GPUI frontend uses mouse input with the engine's default pressure; native multitouch/pressure delivery needs backend work before claiming parity.
- Existing text can be erased but is not yet movable, resizable, or editable after saving. Source cursor fading/trails, screenshot clipboard output, custom hotkey editing, tray menus, automatic startup, X11 display hot-plug reconciliation, localization, and migration of the original application's settings are not ported.
- The Rust UI is a replacement toolbar using Lucide icons, not Epic Pen's toolbar artwork or layout. It currently exposes 16 quick colors plus a custom color picker.
- Billing, original account activation, advertising, telemetry, signing, and the original updater are not integrated. The Rust application does not modify or activate the original Epic Pen installation.
- Mixed-DPI and multiple-display coordinates have explicit physical positioning and bounded region conversion, but broad hardware/compositor validation and a real Windows desktop run remain required.
- Native GNOME region screenshot saving is verified end to end. Clipboard workflows and real Windows capture still need validation.

## Reproduce analysis

The live official download URL can change. Verify the hashes in the manifest before comparing a newer download with this port.

```sh
cargo run --manifest-path scripts/extract/Cargo.toml -- reference/EpicPenStandalone.exe reference/extracted
python3 scripts/unbundle.py 'reference/extracted/{app}/EpicPen.exe' reference/assemblies

dotnet tool install ilspycmd --tool-path .tools --version 11.1.0.9782
.tools/ilspycmd -p -r reference/assemblies -o reference/decompiled-app reference/assemblies/epicpen.dll
.tools/ilspycmd -p -r reference/assemblies -o reference/decompiled-EpicPenStandard reference/assemblies/EpicPenStandard.dll
.tools/ilspycmd -p -r reference/assemblies -o reference/decompiled-EpicPenInkWindow reference/assemblies/EpicPenInkWindow.dll
.tools/ilspycmd -p -r reference/assemblies -o reference/decompiled-EpicPenUI reference/assemblies/EpicPenUI.dll
.tools/ilspycmd -p -r reference/assemblies -o reference/decompiled-EpicPenCommonUtils reference/assemblies/EpicPenCommonUtils.dll

dotnet run --project scripts/oracle/Oracle.csproj > reference/oracle.json

```
