# Velx guide

Draw on your screen with pens, shapes, text, and a highlighter. Velx is built in Rust for Linux and Windows. See [PORTING.md](../PORTING.md) for provenance and compatibility details.

Commands below run from the repository root.

## Requirements

- **Linux:** GNOME 50 with the included extension for native Wayland (tested on GNOME 50.5), or X11/XWayland. Native KDE, Sway, and Hyprland support is not implemented.
- **Windows:** Windows 10 or 11.
- **Graphics:** Vulkan on Linux; Direct3D 12 on Windows.
- **Building:** Rust 1.95 or newer. Windows builds require the MSVC toolchain and Windows SDK.

## Setup

### Linux dependencies

On Ubuntu:

```sh
sudo apt install build-essential pkg-config libx11-dev libxi-dev libxrandr-dev libxcb-randr0-dev libwayland-dev libxkbcommon-dev libvulkan1 mesa-vulkan-drivers libdbus-1-dev libxkbcommon-x11-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcb-xinput-dev libegl1-mesa-dev libgles2-mesa-dev libglib2.0-dev libfontconfig-dev
```

### GNOME Shell extension

For native Wayland on GNOME, package and install the extension from the repository root:

```sh
mkdir -p dist
gnome-extensions pack --force --out-dir=dist gnome-extension/epic-pen-rust@local
gnome-extensions install --force dist/epic-pen-rust@local.shell-extension.zip
```

After the first install, log out and back in, then enable it:

```sh
gnome-extensions enable epic-pen-rust@local
```

Update the app and extension together. Older extensions are rejected at startup.

### Wayland portals

Install `xdg-desktop-portal` and your desktop's portal backend for screenshots and global shortcuts. Install `data/org.epicpen.EpicPen.desktop` into your applications directory, with `Exec` pointing to the installed `velx` executable. The app ID is `org.epicpen.EpicPen`.

If GNOME uses PrintScreen, reassign its screenshot shortcut before binding it in Velx.

## Run

From source:

```sh
cargo run --locked
```

From a packaged Linux executable:

```sh
./dist/velx-linux-x86_64 --backend=wayland
```

`--backend=auto` (the default) selects native Wayland in a Wayland session. Use `--backend=x11` for X11/XWayland. Both backends use portals for shortcuts and screenshots in Wayland sessions.

## Usage

Select **Pen**, **Highlighter**, a shape, or **Eraser** to mark up the screen. Select the **Pointer** tool or right-click to interact with the apps underneath. **Show / hide marks** hides annotations without removing them; **Clear marks** removes them from every display, and one Undo restores the clear action.

The toolbar includes a pen, highlighter, whole-stroke eraser, line, arrow, rectangle, ellipse, text, five stroke sizes, color controls, undo/redo, and region capture. The More tools menu includes whiteboard/blackboard backgrounds, fade timing, and cursor highlighting. The color popout offers swatches and a custom hue-and-shade picker; arrow keys adjust the focused hue or shade control.

To add text, click the overlay, type, and select **Save** or press Ctrl+Enter. Escape cancels.

Screenshots use the desktop chooser on Wayland and drag selection on X11/Windows. Escape cancels. PNGs are named `velx-<timestamp>.png` and go to `screenshots/` under the working directory.

Marks stay in memory by default. Preferences are stored in the platform's application-data directory.

## Keyboard shortcuts

Default bindings:

- Ctrl+Shift+1: show/hide ink; 2: cursor; 3: pen; 4: highlighter; 5: eraser.
- Ctrl+Shift+6: undo; 7: clear; PrintScreen: region screenshot.
- Ctrl+Shift+L/A/R/E/T: line, arrow, rectangle, ellipse, text.
- Ctrl+Shift+F: cycle fading; W/B: whiteboard/blackboard.
- Ctrl+Shift+[/]: decrease/increase size; 9: previous color; 0: hide/restore toolbar.
- Alt+Shift+1–6: cyan, yellow, magenta, black, green, red.

Your desktop may ask permission or assign different keys. Use the toolbar if a shortcut is unavailable. Ghost mode requires a working restore shortcut; if permission is revoked, the toolbar reappears.

### Compositor bindings

When the shortcut portal is unavailable, bind these commands in your compositor. They control an already-running app:

```sh
velx --action=pen
velx --action=cursor
velx --action=undo
velx --action=ghost
```

Sway example:

```text
bindsym Ctrl+Shift+3 exec velx --action=pen
bindsym Ctrl+Shift+2 exec velx --action=cursor
bindsym Ctrl+Shift+0 exec velx --action=ghost
```

Hyprland example:

```text
bind = CTRL SHIFT, 3, exec, velx --action=pen
bind = CTRL SHIFT, 2, exec, velx --action=cursor
bind = CTRL SHIFT, 0, exec, velx --action=ghost
```

On Sway and Hyprland, use `--backend=x11`. Window placement and stacking depend on the compositor.

## Checks

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

### Wayland integration tests

Install GNOME Shell 50, Python GObject/GTK4/Pycairo/Pillow, and D-Bus tools. Run the Cargo tests above first to produce the executable. These tests use a private headless GNOME session with XWayland disabled and leave your desktop alone:

```sh
python3 scripts/test-native-wayland.py
python3 scripts/test-native-wayland.py --two-monitors
```

Tests cover drawing, window placement, click-through, shortcuts, screenshots, and crash recovery. Artifacts go to the printed temporary directory, or to `--artifacts <new-empty-directory>`.

### X11 checks

Run the native integration test on a private X server with Xvfb, Openbox, and xcompmgr installed. The second command exercises your current X11/XWayland desktop and restores pointer position and focus afterward.

```sh
python3 scripts/test-headless-x11.py
# Requires Xvfb, Openbox, and xcompmgr.
# To exercise an existing X11 session instead:
cargo test --test native_x11 -- --ignored --nocapture
```

### Windows compilation

Build distributable Windows binaries on Windows with MSVC. GPUI compiles its Direct3D shaders there.

For a typecheck from Linux, GPUI offers a check-only override:

```sh
GPUI_RENDER_ALLOW_MISSING_DXBC=1 cargo check --all-targets --locked --target x86_64-pc-windows-gnu
```

This skips shader generation and does not produce a runnable Windows binary.
