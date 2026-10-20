# Desktop dependency reduction without feature loss

Research date: 2026-10-20. Scope: the current Linux and Windows desktop application, with all existing behavior retained. This is research, not an implementation change. Upstream implementation references below are pinned to the versions actually present where possible.

## Applied gentle update

After this research, the accepted constraint was to avoid adding build dependencies to the Windows target (additional lockfile entries for other platforms are allowed).

- Updated global-hotkey 0.8.0 → 0.9.0 and its keyboard-types dependency 0.7.0 → 0.8.3; updated lucide-icons 1.57.0 → 1.60.0. These replace existing packages without adding packages to either platform graph.
- Updated xcap only on Windows, 0.4.1 → 0.9.8, and retained 0.4.1 on other platforms. Used `friendly_name()` on Windows to preserve existing saved monitor keys. WGC remains disabled, retaining GDI capture.
- GPUI's Git revision, x11rb 0.13 and zbus 5 remain unchanged to avoid introducing additional major-version copies.
- Verified final normal/build graphs excluding the app: Windows **358 → 351** packages; Linux **467 → 467**. The whole cross-platform Cargo.lock adds 27 package versions (21 new package names) for the newer xcap's other-platform dependency declarations. These additions are absent from the Windows build graph and the app's selected Linux graph.

The version audit and removal experiments below describe the pre-update snapshot. Package count changes are measured; Windows runtime behavior and build-time improvement still require native validation.

## Version audit before replacement work

Checked the crates.io registry API on 2026-10-20 against the pre-update Cargo.toml and Cargo.lock. Five direct registry dependencies have newer stable releases:

- **global-hotkey: 0.8.0 → 0.9.0**, published 2026-10-16. [Registry record](https://crates.io/api/v1/crates/global-hotkey)
- **lucide-icons: 1.57.0 → 1.60.0**, published 2026-10-20. [Registry record](https://crates.io/api/v1/crates/lucide-icons)
- **x11rb: 0.13.2 → 0.14.0**, published 2026-07-16. [Registry record](https://crates.io/api/v1/crates/x11rb)
- **xcap: 0.4.1 → 0.9.8**, published 2026-08-01. [Registry record](https://crates.io/api/v1/crates/xcap)
- **zbus: 5.19.0 → 6.0.0**, published 2026-10-16. [Registry record](https://crates.io/api/v1/crates/zbus)

The direct dependencies already at their latest stable versions are: ashpd 0.13.13, async-channel 2.5.0, directories 6.0.0, futures-lite 2.6.1, image 0.25.10, palette 0.7.7, perfect_freehand 0.1.1, raw-window-handle 0.6.2, serde 1.0.229, serde_json 1.0.154, tempfile 3.27.0, url 2.5.8, windows-sys 0.61.2. The lockfile also contains older transitive image/windows-sys versions; the direct requirements select image 0.25.10 and windows-sys 0.61.2. A direct dependency being current does not make every transitive copy current. Version evidence comes from the [crates.io registry API](https://crates.io/api/v1/crates) queried per package, not the sometimes-stale docs.rs `latest` redirect.

GPUI and its related crates all pin revision `d52f747a7c4dd15fc0398047a491b7e5a49e578b`; `git ls-remote` reports upstream main at [`9a82fba4e5f1f9194a5489b7a417d164083dd67a`](https://github.com/gpui-ce/gpui-ce/tree/9a82fba4e5f1f9194a5489b7a417d164083dd67a). This is a Git-revision comparison, not a recommendation to track a moving branch. A coordinated GPUI update needs its own API, features and dependency-graph audit.

Prioritize upgrade experiments before taking ownership of native replacements. Windows-only xcap has a measured seven-package reduction. Updating global-hotkey, lucide-icons, x11rb or zbus has no demonstrated count/build-time benefit yet. In particular, GPUI/other platform dependencies still select older x11rb and zbus major versions, so a direct major-version bump can add duplicate versions instead of removing them. Preserve feature behavior and compare per-target graphs after each candidate update. The audit itself made no upgrades; the subsequent gentle update is recorded above.

## Recommendation

Start with a **Windows-only xcap upgrade with a compatibility adapter**: the published 0.9.8 dependency graph shares GPUI's Windows bindings and removes seven net Windows package versions. Preserve the old friendly-name lookup for saved monitor keys and the GDI screenshot backend. This has less implementation ownership than rewriting capture, although runtime parity still needs verification.

For further reduction, the strongest candidates are replacing **xcap** with narrow native implementations using the platform bindings already required by the app, and replacing **global-hotkey** with native registration for the app's fixed shortcut set. Together their hypothetical removal eliminates 15 Windows package versions and 13 Linux package versions. Those are graph experiments, not a promise that a parity-preserving replacement will achieve every removal or a measured build-time saving.

Next, consider a small persistence-directory helper. Bundling the existing icon font can remove another crate with little functional change, but copying stroke geometry into the repository mostly changes who maintains the dependency. Keep the existing screenshot image, persistence safety, color, and editable-text support unless there is a specific replacement with equivalent behavior.

## What the counts mean

The parent research task measured unique packages in `cargo tree -e normal,build` for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`, using a throwaway manifest with this project's dependency declarations/features and a copy of its current Cargo.lock. Each candidate was removed separately; the lockfile was retained rather than upgrading unrelated dependencies. This resolves the dependency graph; it does not compile the app after removing imports.

Baselines excluding the application itself are **358 Windows** and **467 Linux** package versions, including GPUI's workspace packages. Including the application gives 359 and 468. A package at two versions counts twice. These are target-specific normal/build graphs, not every entry in Cargo.lock, and exclude dev-only edges. A declaration is one direct dependency even when removing it prunes many transitive package versions.

| Candidate | Windows removal experiment | Linux removal experiment | Feature-preserving approach |
| --- | ---: | ---: | --- |
| Windows-only xcap 0.9.8 upgrade | 7 net | Unchanged | Preserve friendly_name() and default GDI backend; alternative to full replacement |
| Full xcap replacement | 9 | 10 | Existing native Windows bindings; x11rb RandR and image requests; retain Wayland portal |
| global-hotkey | 6 | 3 | Native Windows registration; X11 grabs; retain Wayland portal |
| directories | 3 | 3 | Preserve exact OS path lookup behavior |
| lucide-icons | 1 | 1 | Bundle the same font and used character mapping |
| perfect_freehand | 1 | 1 | Vendor the exact algorithm; maintenance moves into the app |
| tempfile | 1 | 1 | Keep: safe file replacement is worth this small dependency |
| palette | 0 | 0 | GPUI still requires it |
| gpui_elements | 1 | 1 | Keep: replacing editable text is substantial behavior-sensitive work |

Removing xcap, global-hotkey, directories, lucide-icons and perfect_freehand together is an **upper bound of 20 Windows / 18 Linux package versions** (358 → 338; 467 → 449), before replacement requirements. The xcap upgrade is an alternative and is not additional to its removal. Do not sum independent deltas generally: shared dependencies can change the combined result. Removing a small leaf crate may have negligible compile-time impact; proc macros, duplicated Windows bindings and native dependency setup are more relevant to investigate. Actual release timing requires the existing Windows timing report and comparable cache conditions.

## 1. Replace xcap's used surface, not its complete API

Local use is limited to monitor enumeration in [platform.rs](../src/platform.rs), monitor screenshots, and region cropping. The app does not call xcap's window enumeration, window capture, or video recording. Linux Wayland capture already uses the interactive Screenshot portal in [portals.rs](../src/portals.rs); GNOME display metadata already comes from the extension protocol in [gnome.rs](../src/gnome.rs).

The Windows pruning experiment removes xcap, widestring and the exclusive windows 0.60 family: windows, windows-core, windows-strings, windows-collections, windows-future, windows-implement and windows-numerics. Linux removes xcap, xcb, dbus, libdbus-sys, lazy_static, libwayshot, nix 0.27.1, image 0.24.9 and older wayland-protocols / wayland-protocols-wlr. Other versions/bindings required by GPUI remain.

### Windows

Use the existing windows-sys dependency for native monitor enumeration/metadata and GDI screenshots. xcap 0.4.1's monitor capture uses desktop DC, compatible DC/bitmap, **BitBlt with SRCCOPY**, and GetDIBits, followed by BGRA-to-RGBA conversion. Reproducing that backend does not require implementing DXGI desktop duplication. This preserves the current backend's limits as well as its features; HDR or protected-content improvements would be a separate project. [Pinned xcap capture source](https://github.com/nashaofu/xcap/blob/dd7e49b4baf44b2410161bf8219fec567a25724f/src/windows/capture.rs), [Microsoft BitBlt documentation](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-bitblt).

Parity needs EnumDisplayMonitors/GetMonitorInfoW, primary status, physical bounds including negative coordinates, per-monitor DPI, and the monitor-name/current-ID representation used for saved boards. xcap's name includes display-configuration friendly-name lookup, and its ID is derived from HMONITOR. Changing to a connector string or GPUI UUID without migrating persisted board keys could make saved annotations appear lost. Preserve or explicitly migrate those keys. [Pinned xcap monitor source](https://github.com/nashaofu/xcap/blob/dd7e49b4baf44b2410161bf8219fec567a25724f/src/windows/impl_monitor.rs).

GPUI can supply Windows logical bounds and IDs, but the public PlatformDisplay interface does not expose monitor scale/physical bounds, while WindowsDisplay is crate-private. Its UUID derives from the device name and does not match the current board-key format. A small native metadata layer is still necessary. [Pinned GPUI display implementation](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_windows/src/display.rs), [public interface](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui/src/platform.rs).

A separate throwaway-manifest experiment upgrading to published xcap 0.9.8 measured **358 → 351 external Windows packages**: it replaces xcap and removes seven exclusive windows 0.60-family packages, introducing no other package versions. Apply this only to the Windows target; retain 0.4.1 on Linux until a separate Linux audit. A blanket upgrade introduces different Linux capture requirements and can defeat the reduction goal. This is the first implementation candidate because it removes duplication with less native code to maintain.

There is a concrete compatibility change: 0.9.8 `name()` returns the device name; the 0.4.1 friendly-name behavior moved to `friendly_name()`. The app must use `friendly_name()` on Windows to retain `name-id` saved-board keys. Both versions derive ID from HMONITOR, and 0.9.8 retains GDI capture unless its WGC feature is enabled. Retain default GDI and compare monitor keys/screenshots before accepting the upgrade. The graph result is measured; behavior is source-audited, not runtime-tested. [Published 0.9.8 monitor source](https://docs.rs/crate/xcap/0.9.8/source/src/windows/impl_monitor.rs), [0.4.1 monitor source](https://docs.rs/crate/xcap/0.4.1/source/src/windows/impl_monitor.rs), [published 0.9.8 manifest](https://docs.rs/crate/xcap/0.9.8/source/Cargo.toml).

### Linux

For native X11, reuse x11rb for RandR output enumeration/names/primary metadata and root-window GetImage capture. xcap 0.4.1 enumerates RandR outputs and captures ZPixmap data; the replacement must decode byte order, depth, bits per pixel and scanline padding into RGBA, retaining supported pixel formats and existing crop/error behavior. Reuse existing image 0.25 for the output. [Pinned xcap enumeration](https://github.com/nashaofu/xcap/blob/dd7e49b4baf44b2410161bf8219fec567a25724f/src/linux/impl_monitor.rs), [pinned capture](https://github.com/nashaofu/xcap/blob/dd7e49b4baf44b2410161bf8219fec567a25724f/src/linux/xorg_capture.rs).

**Do not simply replace monitor enumeration with `cx.displays()`.** Pinned GPUI's X11Display represents an X screen, has origin zero and an all-zero UUID. A single X screen can span several RandR monitors. That loses monitor identity and placement parity. [Pinned GPUI X11Display](https://github.com/gpui-ce/gpui-ce/blob/d52f747a7c4dd15fc0398047a491b7e5a49e578b/crates/gpui_linux/src/linux/x11/display.rs).

Keep GNOME Wayland metadata and the portal capture path. Replacing native X11 capture with a portal could add a chooser/permission interaction or require a portal on sessions that currently work without it. The app's current `uses_capture_portal` checks the session even when its rendering backend is X11, so XWayland behavior must also remain. Mixed-DPI coordinates deserve explicit review: local Display::logical_bounds and xcap's scale-adjusted Linux accessors have different coordinate assumptions. Copying only a width/height formula is insufficient.

Risk: medium/high. This exchanges dependency maintenance for native capture code, FFI resource cleanup and monitor handling. It is the largest opportunity, not a trivial manifest edit.

## 2. Replace global-hotkey for the actual bindings

[hotkeys.rs](../src/hotkeys.rs) defines 26 fixed bindings. The app acts on Pressed events only, reports each registration error, and uses successful Ghost registration to decide whether hidden-toolbar recovery is available. Keep that contract and [portals.rs](../src/portals.rs)'s separate Wayland registration/control interface.

On Windows, use RegisterHotKey/WM_HOTKEY with MOD_NOREPEAT via existing windows-sys, preserving a live message loop, wake notifications, partial registration failures, unregistration and shutdown. The existing crate already uses these APIs; its release-event polling is unused by this app. Preserve PrintScreen handling and report OS conflicts. [Pinned Windows backend](https://github.com/tauri-apps/global-hotkey/blob/2a620bf3852008b568f6d36c2baedcc3dd0822f2/src/platform_impl/windows/mod.rs), [RegisterHotKey contract](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey).

On X11, use existing x11rb for passive grabs and key events. Keep NumLock/CapsLock variants, conflict rollback, key repeat behavior and keyboard mapping updates. The current backend uses XKB and maps keysyms to keycodes; replacing that with US-keyboard hardcoded keycodes would lose functionality. A small app-specific binding enum can replace the crate's broad keyboard-types interface, but must still produce exactly the same Wayland accelerator strings. [Pinned X11 backend](https://github.com/tauri-apps/global-hotkey/blob/2a620bf3852008b568f6d36c2baedcc3dd0822f2/src/platform_impl/x11/mod.rs).

The experiment prunes global-hotkey, crossbeam-channel and keyboard-types on both platforms, plus exclusive windows-sys 0.59/windows-targets support on Windows. GPUI still needs keyboard-types 0.9; removing 0.7 removes a duplicate version. Enabling needed existing binding features may change final counts. Risk: medium, especially layout/lock-state behavior on X11. A crate upgrade alone must be measured; it does not automatically align its Windows binding version.

## 3. Replace directories only with compatible lookup

The sole app use is [persistence.rs](../src/app/persistence.rs)'s `ProjectDirs::from("", "", "org.epicpen.EpicPen").data_dir()`. Preserve these exact existing paths:

- Linux: `<XDG_DATA_HOME>/org.epicpen.epicpen/state.json` for an absolute XDG_DATA_HOME; otherwise `<home>/.local/share/org.epicpen.epicpen/state.json`.
- Windows: `<RoamingAppData>/org.epicpen.EpicPen/data/state.json` from the known-folder API, including redirected profiles.
- Lookup failure: existing relative `drawbeam-state.json` fallback.

These transformations come from directories 6.0.0's [Linux source](https://docs.rs/crate/directories/6.0.0/source/src/lin.rs) and [Windows source](https://docs.rs/crate/directories/6.0.0/source/src/win.rs), also inspected in the installed Cargo source. Linux home resolution currently falls back to passwd lookup when HOME is absent/empty. Rust's home lookup behavior must be checked before adopting it; otherwise use the existing native Unix bindings rather than silently losing this case. Relative XDG paths must be ignored. [dirs-sys 0.5.0 source](https://docs.rs/crate/dirs-sys/0.5.0/source/src/lib.rs), [XDG specification](https://specifications.freedesktop.org/basedir/latest/).

Use SHGetKnownFolderPath with FOLDERID_RoamingAppData and free its allocation correctly; reading APPDATA alone is not equivalent. Add the relevant windows-sys features without introducing another bindings version. [Microsoft known-folder API](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath).

Benefit: three package versions on each platform. Risk: low/medium if exact-path equivalence is verified, high user impact if old saves become undiscoverable. Do not rename the old application directory as part of this work.

## 4. Small crates: external count versus owned third-party code

**lucide-icons:** [icons.rs](../src/app/view/icons.rs) uses embedded font bytes and icon-name lookup with Pencil fallback. Bundle the exact 1.57.0 font, a reviewed mapping for all names used in the app, and that fallback. This keeps rendering identical and removes one registry crate with no enabled nonoptional dependencies. Keep the licenses in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) and provenance/hash of the font. This reduces fetched Rust packages, but the font remains an externally authored asset requiring updates. [Versioned published source](https://docs.rs/crate/lucide-icons/1.57.0/source/), [upstream repository](https://github.com/WhySoBad/lucide-icons-rs).

**perfect_freehand:** the published 0.1.1 manifest has no dependencies. Vendoring removes only one package. [geometry.rs](../src/geometry.rs) and [geometry/pressure.rs](../src/geometry/pressure.rs) depend on point generation, stroke outlines, options and vector helpers; a replacement must preserve all of them, including pressure/taper behavior and arrow geometry. Copying the exact MIT algorithm can preserve behavior, but creates an owned maintenance fork and does not eliminate its third-party origin. Keep attribution. Prefer retaining this small dependency unless reducing registry fetches itself is the priority. [Pinned manifest](https://github.com/sibaiper/perfect_freehand/blob/e76196d9e8fddd5b31c1d9da7ba37a9041af7fdc/Cargo.toml), [pinned implementation](https://github.com/sibaiper/perfect_freehand/tree/e76196d9e8fddd5b31c1d9da7ba37a9041af7fdc/src).

**Keep for now:** tempfile implements the current state-save flow with a unique same-directory file and atomic persistence; std::fs::write is not equivalent. palette is already transitive and its removal saves zero package versions. gpui_elements provides the editable text state, input bindings, and text area in [view/text.rs](../src/app/view/text.rs); a one-package saving does not justify risking editing/selection/IME behavior. image, serde, async utilities, URL handling, ashpd and zbus supply used behavior or overlap the GPUI graph; deleting a direct declaration alone does not prove an external package disappears.

## Verification before accepting an implementation

1. Recompute both target normal/build graphs after replacement, inspect duplicates and features, and retain Cargo.lock stability. Compile/check and Clippy on Windows as well as Linux; a Linux-only check cannot validate Windows FFI. Run relevant repository lint, formatting and typecheck commands. Builds are only run when requested.
2. Compare old/new monitor metadata and saved board keys on single/multiple displays, mixed DPI, negative origins, rotation, mirrored outputs, primary changes, hotplug and reconnect. Existing drawings must reopen on the same display.
3. Compare full-display/region screenshots against the current backend: crop edges, color channels, row stride, output dimensions, overlay visibility and failure messages. Exercise 8/16/24/32-bit X11 pixel formats supported by the existing capture path and resource cleanup on Windows errors. Confirm GNOME Wayland and forced-X11/XWayland portal behavior separately.
4. Exercise every shortcut while focused/unfocused and with the toolbar hidden, NumLock/CapsLock states, non-US layouts, held keys, rebinding/keymap changes, conflicts and shutdown. Preserve partial-success reporting and Ghost recovery. Confirm Wayland accelerator strings and compositor action control still work.
5. Compare old/new state paths for ordinary, redirected and non-ASCII profiles; absolute/relative/empty XDG variables; missing/empty HOME; and failure fallbacks. Test saved settings/boards and replacement failures without corrupting the original file.
6. If bundling font/geometry, verify every icon name/fallback and stroke results for pressure, taper, repeated points, short strokes, highlighters and arrows against the pinned implementation. Keep notices and provenance reviewable.
7. Compare Windows timings only with the same toolchain/profile/features and equivalent cold/warm cache conditions. Report wall time and compilation bottlenecks separately from package counts. No build-speed improvement has been measured by this research.
