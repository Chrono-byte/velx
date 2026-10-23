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

The original extraction used `penSizeToFloat2` (0.605 exponent coefficient) for ink and shapes and `TextSurface.sizeToNum * 30` for text. The Excalidraw tool path described below now uses separate stroke scales and a 20px default text size; saved marks retain their stored widths and font sizes. Fade hold/duration pairs remain 1/0.8, 2/1, 5/1.5, and 10/2 seconds.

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


## Excalidraw native tools

The native drawing-tool reference is [Excalidraw revision b7de45e8](https://github.com/excalidraw/excalidraw/tree/b7de45e88111f5680ae4bb3c3f3541c7d3b279fe). The requested scope excludes live web embeds and AI wireframe-to-code. At the user’s request, automatic recognition extends upstream with closed triangle fitting and a stricter four-sided diamond check; triangles are native closed-line polygons with live previews. Pointer passthrough and highlighter remain Velx extensions.

Automatic shapes show live non-line recognition previews at 70% opacity with seed 1; release re-recognizes raw samples. Preview geometry is transient and excluded from persistence and undo. At finalization, recognized lines with different binding targets become arrows (including one blank endpoint), while lines within one shape or touching no shape remain lines. This also runs when switching tools mid-gesture. Precise upstream orbit/inside endpoint placement remains part of the binding gap below. The trail uses upstream width scaling and 20% opacity, but its outline/color are still adapted.

Native implementations exist for selection, lasso, rectangle, diamond, ellipse, arrow, line, free drawing, text, images, eraser, hand, frame, sticky note, laser pointer, automatic shapes, and bucket fill. Tool coverage alone does not establish full 1:1 interaction or visual parity.

The shared implementation includes per-display scene viewports, zoom about a pointer, temporary Space panning, selection movement and corner resizing (including anchor-crossing flips for unrotated strokes), rotation, line/arrow vertex editing, undoable style changes, frame membership/clipping, shape-relative arrow bindings, and separate transient laser state. Old saved marks still deserialize; the nine legacy size slots are retained. New metadata stores shape identity, stable seeds, rotation, styles, frame ownership, and bindings. Saving during a transform uses the last committed board snapshot.

Upstream-derived code and references:

- `geometry/uniform.rs`: `laserTrails.ts` time/sample-count decay and `laser-pointer/src/state.ts` variable-width outlines, alongside the existing constant-width pen port.
- `geometry/recognize.rs`: `element/src/convertToShape.ts` recognition and `math/src/pca.ts` moments/principal axes.
- `geometry.rs`: `getDiamondPoints`, basic arrowhead size/angle rules, and native polygon/segment helpers.
- `geometry/rounded.rs`: upstream adaptive rectangle and proportional diamond corner paths. 450 fixtures compare seeded operation streams across sizes, roughness, dash styles and fill patterns.
- `geometry/rough.rs`: `element/src/shape.ts` drawing options, backed by native `rough-rs` generation. Excalidraw pins Rough.js 4.6.4; the tested subset is compared to that version, even though rough-rs targets 4.6.6.
- `geometry/arrowheads.rs`: all 14 upstream arrowhead variants at either endpoint, including cardinality composites, short-segment clearance, curved tangents and hollow background masks.
- `geometry/dash.rs`: shared dashed/dotted curve geometry for native painting and hit testing. Stroke widths, dash arrays, rounded caps and arrowhead overrides follow upstream.
- `geometry/selection_curve.rs`: upstream `getCurveShape` and points-on-curve subdivision at tolerance 10, using the undashed Rough.js body and excluding arrowheads. 168 differential cases cover rotation, roughness, stroke styles, filled loops, near-closed paths and open lines with saved fill. Closed curves use upstream odd-pass extraction and five-pixel simplification; only line loops within the eight-pixel endpoint threshold receive fill.
- `geometry/lasso.rs`: nonzero winding, inclusive boundary enclosure, segment interval containment and frame clipping. Its 507 upstream enclosure fixtures cover concave, repeated-winding and boundary cases.
- `geometry/bucket.rs`: native planar arrangement, six-pixel gap bridges, bounded-face selection and island contours. This is an implementation of the upstream approach, not a line-for-line translation of its full visibility pipeline.
- `scripts/excalidraw-tools-reference.mjs`: emits fixtures from the pinned source and its Rough.js version. It evaluates the upstream diamond function and transpiles the upstream recognition functions rather than recreating their classification in the generator.

`src/tests/fixtures/excalidraw-tools.json` covers 60 laser cases, five diamond cases, 24 recognition cases and 32 seeded rough drawing cases. Rust tests compare outline coordinates, classifier outputs, operation-set ordering, operation counts, operation types and floating-point payloads. `src/tests/fixtures/excalidraw-arrowheads.json` adds 840 comparisons across all 14 arrowheads, both endpoints, ten path scenarios and three stroke styles, including resolved widths and dash arrays. Existing pen-library differential fixtures remain in place. Interaction tests cover multi-point paths, vertex editing, transforms, pan/zoom, image placement/serialization, note re-editing, cancellation, fills with islands, binding updates, frame clipping, and committed snapshots.

To regenerate fixtures, check out the pinned Excalidraw revision separately, install `roughjs@4.6.4` with Bun into a separate reference directory, then run:

```sh
bun apps/desktop/scripts/excalidraw-tools-reference.mjs /path/to/excalidraw /path/to/reference-dependencies
bun apps/desktop/scripts/excalidraw-rounded-reference.mjs /path/to/excalidraw /path/to/reference-dependencies
bun apps/desktop/scripts/excalidraw-arrowheads-reference.mjs /path/to/excalidraw /path/to/reference-dependencies
bun apps/desktop/scripts/excalidraw-lasso-reference.mjs /path/to/excalidraw
bun apps/desktop/scripts/excalidraw-selection-curves-reference.mjs /path/to/excalidraw /path/to/reference-dependencies
```

### Remaining 1:1 differences

These are compatibility gaps, not excluded tools:

- Elbow routing, orbit/inside binding geometry, bound labels, object/grid snapping, and group editing are not ported.
- Image cropping is not implemented. Clipboard paste imports native image data, SVG text, or the first copied image file at the pointer using the shared decoder. Text-to-canvas paste measures native text, places each nonempty line separately with paragraph spacing, normalizes tabs/newlines, and groups insertion into one undo step. Shift-paste keeps a single text element. Multiple-file paste and Excalidraw element clipboard interchange remain unfinished; text viewport edge adjustment and original/unwrapped text metadata also remain gaps. SVG import retains its vector source and a PNG fallback; native SVG image rendering is checked at multiple sizes and with flips. Horizontal/vertical image flips are supported through corner resizing, with saved orientation and normalized bounds. GIF import uses its first decoded frame.
- New text and notes use bundled Excalifont for native measurement, editing and font-aware SVG rendering, with upstream line height/baseline metrics. Saved marks without font metadata retain native sans-serif, including re-editing. All 561 glyph advances/outlines match upstream subsets, and a raster test compares actual text to the bundled glyph outline. The remaining upstream font families, font picker and browser-equivalent fallback/shaping remain unfinished. Text edits happen directly on the canvas with click-away commit and Escape cancellation; native visual verification of editing remains outstanding. Sticky-note wrapping/layout does not reproduce every upstream font-fitting rule or creation-date footer.
- Lasso still needs exact curve-boundary intersection tests beyond sampled outline containment, overlap mode, and group handling. Frame resize reconciles individual membership, retains intersecting existing children, captures newly enclosed elements, and preserves other-frame ownership. Group membership reconciliation and editable frame names remain incomplete.
- Bucket fill does not yet reproduce the full upstream occlusion/clipping, curved-boundary, or restylable-region matching pipeline. It bounds arrangement input to 2,048 segments.
- Text and rotated-element resize flips, upstream handle placement/visibility rules, automatic-shape trail geometry/color fidelity, all selection modifier combinations, and the complete property panel remain unfinished.
- The native toolbar is adapted to the overlay, with separate Shapes and Toolbox drawers. Native desktop interaction and visual QA must still run on Linux and Windows; unit and differential tests do not replace that verification.

The current result is a complete native tool catalog with a tested compatibility subset. It must not be presented as a verified 1:1 port while these gaps remain.
