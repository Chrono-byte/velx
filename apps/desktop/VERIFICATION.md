# Verification

## Multi-monitor input coverage — 2026-10-20

The native GNOME harness now creates an input stream for each monitor and translates desktop coordinates into the selected stream's local coordinates. Previously all injected gestures used the primary monitor's stream, so the second screen had placement coverage only. The suite now draws on every monitor, verifies visible ink at the intended location, checks that other monitors remain unchanged, and verifies that Undo removes the mark from the correct board. The full two-monitor suite passed, including the long-stroke, menu, capture, and recovery checks, with zero CPU ticks in its half-second idle sample. Artifacts are under `artifacts/multi-monitor-input`.

Desktop formatting/Clippy, repository type checks, Python byte-compilation, and `git diff --check` pass. Oxlint passes; repository-wide Oxfmt check reports an existing formatting difference in the unchanged generated `apps/web/src/routeTree.gen.ts`.

This strengthens shared per-monitor input and rendering coverage on Linux. Real Windows mixed-DPI placement, physical hot-plug, composition, and strokes crossing a monitor boundary remain unverified; passing this suite does not establish those behaviors on Windows.

## Completed stroke and Windows fixes — 2026-10-20

Freehand rendering now seals and caches overlapping sections of at most 256 samples. Appending one point tessellates at most 512 samples, irrespective of the stroke's accumulated history; copying/painting the existing mesh remains proportional to visible geometry. Releasing a stroke promotes its preview mesh into the completed-element cache instead of rebuilding the history. Raw samples, saved data, undo grouping, and the reference erasure geometry are preserved. Opaque sections compose before a single stroke opacity operation, preventing dark highlighter joins or changing fade opacity at crossings. Pathological sections that exceed the tessellator's index limit subdivide further instead of dropping the mark.

The deterministic 4,096-sample crossing fixture now takes approximately 4–6 ms to extend in the local debug harness, versus approximately 372 ms for the previous full rebuild. A cold rebuild is approximately 50–68 ms and is no longer the append/release path. These are CPU measurements, not Windows frame times. Coverage tests compare section meshes to full outlines for normal pen, pressure pen, and highlighter, with under 2% differing coverage pixels in those fixtures. A native regression checks a long self-crossing highlighter's uniform alpha, identical active/committed pixels, and whole-stroke undo.

Windows surfaces use owned handles and physical monitor placement, explicit borderless popup styles, suppressed DWM borders/corner clipping, stable initialized layered composition, and client-to-window clipping offsets with outward rounding. GPUI's cached nonclient metrics are refreshed after removing the frame, avoiding stale-border resize loops. The opaque swap-chain environment override is ignored in this process before threads start because this overlay requires DirectComposition transparency. Background monitor polling detects changes without driving idle repaints, preserves the selected monitor identity, and recovers an off-screen toolbar after disconnection. Menu content keeps its padding and controls can wrap or scroll.

Validation: all 59 ordinary Rust tests pass; the explicit drawing profiler, Linux formatting/Clippy, repository type checks, and Windows GNU cross-target Clippy pass. The Windows test binary links with `GPUI_RENDER_ALLOW_MISSING_DXBC=1`; it is not a distributable build. The private two-monitor GNOME suite passed drawing, text, fading, menu placement/edge fitting, click-through, undo, capture, Ghost, and companion-loss recovery with zero CPU ticks in its half-second idle sample. Menu screenshots were inspected for padding and four rounded corners. Artifacts are under `artifacts/windows-fixes-wayland-clean` and `artifacts/windows-fixes-long-ink`.

A Windows-only hidden-window regression covers actual Win32 frame/client geometry without constructing a GPU device. It compiles and links here, but Wine cannot load the complete test binary because `icuuc.dll` is absent. Real Windows GPU composition, desktop/video updates, physical hot-plug, and frame times still require Windows runtime verification. The first native Linux attempt was blocked by inherited AppImage/Electron environment variables launching the Python probe incorrectly; rerunning with those variables removed passed. No live desktop configuration was changed.

## Long-stroke lag investigation — 2026-10-20

The tester confirmed that drawing lag grows during long strokes. The supplied messages also distinguish a Windows desktop-rendering freeze while menus or drawing tools are active, restored by Pointer; that composition symptom is not established by CPU geometry measurements.

The drawing diagnostic exercises the actual stroke builder with default mouse pen options, simulated pressure, and highlighter input. Its deterministic crossing-stroke fixture grows from 64 to 4,096 samples at 1.5× scale. It now lives outside the test suite; run it explicitly with `cargo run --release --locked --example profile_drawing`.

- Default pen in the debug test took approximately 0.9 ms at 64 samples, 18 ms at 1,024 samples, and 372 ms at 4,096 samples per rebuild. Outline generation alone took only 1.7 ms at the largest size; filling/tessellating the crossing outline dominates. The resulting mesh contained 127,503 expanded vertices.
- A temporary optimized harness using the same geometry source and Lyon quadratic-path/fill configuration measured 0.1 ms, 1.5 ms, and 26 ms for tessellation at those sizes. The largest optimized outline took 0.6 ms. This excludes GPUI vertex expansion, painting, presentation, and Windows composition; these are not Windows frame-time measurements. The temporary harness was removed.
- Previously each pointer move notified the shared application immediately and woke another global notification/reconciliation cycle. Every view observes the application, so that amplified rendering across monitors. Motion now invalidates the drawing view directly. Start, release, commands, fading, and other application events retain shared updates.
- Active strokes now use the existing geometry cache through weakly owned immutable snapshots. Repainting an unchanged draft reuses its tessellation; a real sample invalidates it without copying the sample buffer. Duplicate pointer positions preserve the cache. Sixty cached geometry lookups took about 0.03 ms in the debug harness; that timing excludes painting and GPU work.

All 53 ordinary Rust tests pass, including active-draft cache reuse/invalidation, unchanged sample-buffer ownership, existing pressure/geometry comparisons, erasing, undo, and persistence. The timing harness is run explicitly and the native X11 test remains ignored. Linux/Windows cross-target Clippy, formatting, and repository type checks pass.

This initial investigation still rebuilt each newly extended outline in full. The subsequent section-based renderer described above removes that historical limitation; native Windows frame-time and composition verification remains outstanding.

## Windows overlay corrections — 2026-10-20

The reported Windows screenshot shows overlapping transparent window frames and a clipped toolbar. The corrections explicitly apply borderless Win32 popup styles, place monitor surfaces through their owned HWNDs in physical pixels, and choose popout monitors before converting to local logical coordinates. The previous title-based placement searched for monitor titles while the surfaces used random tokens. Menu padding now belongs to an unshrinking content container inside the scroll viewport, with wrapping control rows.

Windows visibility changes now happen only on transitions, and the toolbar is no longer raised on every pointer event. Hovering over an ink surface without drawing no longer invalidates the shared application. Layered composition stays enabled when switching between Pointer and Pen, and newly layered windows receive their required opacity initialization. This targets the reported clear rectangle and frozen background without taking a desktop snapshot. Microsoft documents [layered-window initialization and hit testing](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows) and supports [layered DirectComposition targets](https://learn.microsoft.com/en-us/windows/win32/directcomp/basic-concepts#composition-target-window).

- All 52 Rust tests passed; the live X11 test remains ignored. Two new tests cover mixed-DPI monitor selection and negative/fractional monitor coordinates. Replaying the previous monitor-selection calculation failed at the expected wrong-monitor assertion; restoring the correction passed.
- Repository lint/format and type checks, Rust formatting, and Windows GNU cross-target Clippy with warnings denied passed. The Windows check used `GPUI_RENDER_ALLOW_MISSING_DXBC=1`, so it does not validate shaders or produce a distributable Windows executable.
- There is no real Windows runtime evidence yet. Live desktop/video updates behind ink, native click-through, frame times, frame removal, and placement on multiple Windows monitors still require runtime verification. No frame-rate improvement is claimed from compilation or unit tests. A native Linux UI rerun was unavailable because Xvfb, Openbox, and xcompmgr are not installed in this environment.

## Compact toolbar popouts — 2026-10-16

Quick controls now fit their contents and open eight pixels below the bar. GPUI’s anchored layout handles flipping and keeping controls within the selected monitor; oversized contents scroll. Dragging the bar dismisses the popout; reopening uses the new bar position.

- `cargo test --all-targets --locked`: **37 passed**; native placement and input are exercised separately below.
- Formatting, Linux Clippy, Windows cross-target Clippy with `GPUI_RENDER_ALLOW_MISSING_DXBC=1`, and Python byte-compilation passed. Windows remains check-only.
- The native X11 test passed with a compact, correctly positioned popout and selection dismissal, alongside drawing, shortcuts, stacking, and click-through. Cold software-Vulkan runs exposed an asynchronous X11 move being lost when its temporary connection closed; moves now wait for the server acknowledgement.
- Private native GNOME runs passed with one and two monitors. They check the 352×88 size picker, transparent-margin click-through, dismissal on dragging, and usable controls flipped above the bottom-right edge. With notification banners enabled, opening and reopening the transient popout produces no GNOME “is ready” banner. The same screenshot check reproduced the banner before transient parenting.
- The existing native drawing, text, fade, halo, Ghost, portal capture, and companion-loss checks still pass. The GNOME companion files are unchanged; toolbar geometry comes from its existing Status method.

## GPUI-CE port — 2026-10-16

The frontend now uses GPUI-CE revision `d52f747a7c4dd15fc0398047a491b7e5a49e578b`. Pointer is a tool, with no separate Draw toggle. Mouse input is the agreed scope; native touch/force delivery and real Windows desktop behavior are not claimed. The GNOME companion files and protocol are unchanged.

- Rust formatting and Linux Clippy with warnings denied passed.
- `cargo test --all-targets --locked`: **37 passed**; the desktop test is ignored here and exercised separately below.
- The private Xvfb/Openbox/xcompmgr run passed the native X11 test: ARGB transparency, input regions, global shortcuts, visible ink pixels, toolbar stacking, and Pointer restoration. CI runs this test with `python3 scripts/test-headless-x11.py`.
- The private native GNOME suite passed with one and two monitors. It includes direct Pointer-to-Pen selection, actual text input and erasure/undo, drawing/fade pixels, halo lifecycle, Ghost restoration, portal captures and cancellation, authenticated lease isolation, crash cleanup, and safe companion removal. Its half-second idle samples recorded zero app CPU time.
- Windows cross-target Clippy passed with `GPUI_RENDER_ALLOW_MISSING_DXBC=1`. That is a typecheck without generated Direct3D shaders, not a Windows executable or runtime test. Distributable Windows builds require Windows/MSVC.
- Persistence tests cover legacy RON/JSON import without modifying the legacy file, repeated atomic replacement, and autosave during active input. Contact/pressure engine tests remain, independently of mouse-only native input delivery.

See [the migration notes](docs/GPUI-CE-PORT.md) for architecture, persistence, and platform scope. Earlier results below describe the eframe frontend and its previous build requirements.

## Earlier frontend verification

Verified locally on 2026-10-16 UTC using Rust 1.97.1, GNOME Shell/Mutter 50.5, and .NET SDK 10.0.112.

## Automated checks

- `cargo fmt --all --check`: passed.
- `cargo clippy --all-targets --locked -- -D warnings`: passed on Linux.
- `cargo test --all-targets --locked`: **25 passed** (13 application/platform tests and 12 behavior tests); the live X11 test is intentionally ignored in this ordinary run.
- `cargo clippy --all-targets --locked --target x86_64-pc-windows-gnu -- -D warnings`: passed.
- `cargo test --target x86_64-pc-windows-gnu --no-run --locked`: all Windows application/test executables linked. They were not executed on a real Windows desktop.
- `node --check gnome-extension/epic-pen-rust@local/extension.js`: passed.
- Python byte-compilation of `scripts/test-native-wayland.py` and `scripts/unbundle.py`: passed.
- Extraction-helper formatting/Clippy and the .NET oracle passed during the original extraction work. The recovered vendor methods remain the oracle for numerical Rust comparisons.

## Native Wayland

The black-box runner starts a private GNOME 50 compositor with `--headless --no-x11`, an isolated session bus and settings, and `DISPLAY` unset. A separate GTK4 Wayland application provides the click-through target. Input is injected only into that private compositor through Mutter RemoteDesktop. An independent GNOME screenshot service provides the pixel oracle.

Passed with one 1280×800 monitor and with 1280×800 plus 960×600 monitors:

```sh
python3 scripts/test-native-wayland.py
python3 scripts/test-native-wayland.py --two-monitors
```

Checks cover native Wayland window credentials, exact full-monitor placement on every monitor, transparent composition over a native application, cursor-mode click-through, all 26 shortcut registrations, tool switching over native focus, drawing/undo pixels, toolbar Ghost hide/restore, actual region PNG saving, rejection of foreign session callers, shortcut reclamation after process death, default native backend selection, and harmless companion removal while drawing is enabled. The saved PNG's dimensions and content are compared against the independent screenshot crop. Drawing/capture interactions run on the primary monitor; the second monitor has placement checks.

The packaged Linux executable is also exercised with `--binary dist/epic-pen-rs-linux-x86_64`. Local screenshots, logs, and JSON results are under `artifacts/native-wayland*`; these generated artifacts and temporary desktop configuration are ignored by Git. The companion ZIP is checked against its source files.

These tests found and corrected GNOME work-area displacement, input-region picking that stayed cached after click-through changes, early attempts to stack windows before they were mapped, and a recovery toolbar falling behind a fullscreen application when its companion was disabled. Failure handling also cancels pending capture and restores the toolbar immediately.

## X11/XWayland and distribution

The live X11/XWayland test also passed after the Wayland integration:

```sh
EPIC_PEN_ARTIFACT_DIR=artifacts cargo test --test native_x11 --locked -- --ignored --nocapture
```

It verifies ARGB32, input pass-through, global tool shortcuts, visible drawing pixels, toolbar stacking, and return to cursor mode, then restores pointer/focus. It explicitly selects `--backend=x11`. A toolbar screenshot is at `artifacts/toolbar-linux.png`.

The packaged executables in `dist/` come from the Cargo test profile with debug information removed; they are not optimized release builds. `dist/SHA256SUMS` covers both executables and the GNOME companion ZIP. The user's live GNOME extension installation and session configuration were not changed.

This evidence does not establish full Epic Pen parity, native KDE/wlroots support, real mixed-DPI/multi-GPU hardware behavior, physical hot-plug behavior, hardware stylus calibration, or real Windows desktop behavior. Fractional/negative-origin coordinate conversion has unit coverage. Remaining scope is recorded in `PORTING.md`. CI configuration exists but has not been run on a remote runner.

## Responsiveness changes

The event-driven GNOME bridge, geometry caches, repaint scheduling, and one-frame Vulkan presentation queue passed 40 Rust tests, Linux Clippy, Windows GNU cross-target Clippy, Rust formatting, JavaScript syntax checking, and Python byte-compilation. The live X11 test remains ignored; these changes were not exercised on a real Windows desktop.

Native GNOME tests passed with one and two monitors. Added checks verify that idle layout work stops, pointer sampling starts and stops with the halo, and pointer motion wakes and moves the halo. Existing drawing, undo, fading, click-through, Ghost recovery, capture, lease isolation, crash cleanup, and companion-loss checks still pass. Artifacts are in `/tmp/epicpen-events-final-one` and `/tmp/epicpen-events-final-two`.

An idle trace revealed that repeated viewport commands themselves requested another egui frame. Sending commands only when their values change reduced measured application CPU time from 0.20 seconds over a two-second idle sample to 0.00 at the measurement's 0.01-second resolution. This is a local debug-profile observation, not an input-latency benchmark.

## Desktop portal migration

The companion now uses protocol 4 and has no screenshot or accelerator-registration API. Shortcuts and capture live in the desktop-independent Rust portal module; compositor keybindings can use the application's action command interface.

- `cargo test --all-targets --locked`: 40 passed; the live X11 test remains ignored.
- Rust formatting, Linux Clippy, Windows GNU cross-target Clippy, JavaScript syntax checking, Python byte-compilation, and desktop-entry validation passed.
- Private D-Bus tests cover binding denial and session cleanup, session-scoped shortcut delivery, action IPC validation, binding changes, and session closure disabling the Ghost recovery shortcut. CI explicitly installs `dbus-daemon` for these tests.
- The real GNOME portal frontend/backend passed native tests with one and two monitors, including approving all 26 shortcuts, shortcut-driven drawing, Ghost recovery, desktop area selection and PNG pixel verification, screenshot cancellation, action commands, crash/restart cleanup, and companion removal. The test now supplies its private environment to the private bus daemon as well, keeping activated portal services inside the isolated test environment.

Artifacts are in `/tmp/epicpen-portals-native-9` and `/tmp/epicpen-portals-native-two`. The final checks include the concurrent Lucide icon changes. No live extension, desktop entry, compositor keybinding, or portal configuration was installed or changed.

The final PR snapshot also passed both native suites without the separate icon changes. Its artifacts are in `/tmp/epicpen-pr-native-one` and `/tmp/epicpen-pr-native-two`. No live extension, desktop entry, compositor keybinding, or portal configuration was installed or changed.

These results verify the shared portal/control services and GNOME integration. They do not establish native Sway/Hyprland overlay support; that still needs the layer-shell backend. Sway's lack of a Global Shortcuts portal is handled through explicit compositor action bindings documented in [the guide](docs/guide.md#compositor-bindings). The app and companion must be updated together for protocol 4.
