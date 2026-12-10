# Velx guide

Draw on your screen with pens, shapes, text, and a highlighter. Velx is built in Rust for Linux, macOS, and Windows.

Commands below run from the repository root.

## Requirements

- **Linux:** a Wayland compositor advertising `zwlr_layer_shell_v1`, GNOME 50 with the included extension (tested on GNOME 50.5), or X11/XWayland.
- **Windows:** Windows 10 or 11.
- **Graphics:** Vulkan on Linux; Direct3D 11 on Windows.
- **Building:** Rust 1.100 or newer. Windows builds require the MSVC toolchain and Windows SDK.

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

### Layer shell

On compatible compositors, including Sway, Hyprland, and KDE Plasma, `auto` and
`wayland` select layer shell automatically. To require it explicitly:

```sh
velx --backend=layer-shell
```

Velx uses GPUI's native implementation of the same `zwlr_layer_shell_v1` protocol
used by GTK Layer Shell. Installing GTK Layer Shell is unnecessary. GNOME continues
to use the companion extension because it does not advertise this protocol.
An explicit `layer-shell` request fails with an explanation on an unsupported compositor.

Each output gets its own transparent ink surface with click-through in Pointer
mode. The toolbar and popouts sit above the ink without reserving desktop space.
Output changes are checked every two seconds. Output names keep board identities
stable; the first output in that stable order hosts the toolbar because Wayland
does not define a primary output.

The toolbar is fixed 24 logical pixels from the left and 48 from the top of its
output; dragging it is currently unavailable. Desktop-wide cursor highlighting
requires the GNOME companion and is unavailable with layer shell. Ink uses the
`top` layer to keep the controls accessible, so compositor fullscreen windows may
cover it. Screenshots and global shortcuts depend on your desktop's portals;
use the compositor bindings below when the shortcut portal is unavailable.

Layer shell has compile-time and unit-test coverage; compositor interaction still
needs verification on Sway, Hyprland, and KDE Plasma.

## Usage

Select **Pen**, **Highlighter**, a shape, or **Eraser** to mark up the screen. Select the **Pointer** tool or right-click to interact with the apps underneath. **Show / hide marks** hides annotations without removing them; **Shift-click Eraser** removes them from every display, and one Undo restores the clear action.

The toolbar includes a pen, highlighter, whole-stroke eraser, stroke sizes, color controls, undo/redo, and region capture. **Shapes** contains rectangle, diamond, ellipse, arrow, line, and automatic shape drawing. **Toolbox** contains selection, lasso, hand, text, image, frame, laser pointer, sticky note, and bucket fill. The More tools menu includes whiteboard/blackboard backgrounds, fade timing, and cursor highlighting. The color popout offers swatches and a custom hue-and-shade picker; arrow keys adjust the focused hue or shade control.

Open **Toolbox** and choose **Select** to edit existing marks. Click a mark or drag a box around marks; Shift-click adds or removes a mark. Drag the selection to move it, or drag a corner handle to resize it. Text resizes proportionally. Selection stays on one display. Escape cancels an active drag and returns to Pointer mode.

While the overlay has focus, V selects the selection tool, Ctrl+A selects all marks on that display, Ctrl+D duplicates the selection, and Delete or Backspace removes it. Arrow keys move selected marks by one logical pixel; Shift+arrow moves by ten. Ctrl+Z undoes and Ctrl+Shift+Z or Ctrl+Y redoes an edit. A drag is one undo step.

Draw a line or arrow by dragging, or click successive vertices and press Enter or double-click to finish a multi-point path. Select a line or arrow and drag its vertex handles to edit it. Shift constrains lines to 15-degree increments and boxes to squares; Alt draws boxes from their centers. Arrows bind to nearby shapes and follow them when moved.

The **Hand** tool pans the drawing. Hold Space to pan temporarily, scroll to pan, and Ctrl+scroll to zoom around the pointer. Ctrl+0 resets the view. Drawings retain their scene coordinates and view changes do not enter undo history.

**Image** opens a file picker for PNG, JPEG, GIF, or WebP. Click the overlay after choosing a file to place it. **Frame** contains and clips enclosed marks; moving a selected frame moves its contents. **Laser pointer** draws red trails that decay over one second and are excluded from saved marks and undo history. **Draw shape** recognizes hand-drawn rectangles, diamonds, ellipses, lines and arrows. **Bucket fill** paints enclosed regions; separate outlines inside the region remain holes.

Use **Shapes → Style…** or **Toolbox → Style…** for sketch roughness, background fill, fill pattern, opacity, and **Keep tool active**. Shape tools return to selection after insertion unless locked. The pen remains active for repeated strokes.

To add text or a sticky note, click the canvas and type directly on it. Click elsewhere or press Ctrl/Cmd+Enter to finish. Double-click existing text or a note with the selection tool to edit it in place. Escape cancels.

Live web embeds and AI wireframe-to-code are unsupported. See [Known limitations](#known-limitations) for current drawing-tool gaps.

Screenshots use the desktop chooser on Wayland and drag selection on macOS, X11, and Windows. On macOS, give Velx Screen Recording permission when prompted. Escape cancels. PNGs are named `velx-<timestamp>.png` and go to `screenshots/` under the working directory.

Marks stay in memory by default. Preferences are stored in the platform's application-data directory.

## Keyboard shortcuts

Default bindings:

- Ctrl+Shift+1: show/hide ink; 2: cursor; 3: pen; 4: highlighter; 5: eraser.
- Ctrl+Shift+6: undo; 7: clear. Use Ctrl+Shift+S on macOS or PrintScreen on Linux and Windows for a region screenshot.
- Ctrl+Shift+L/A/R/E/T: line, arrow, rectangle, ellipse, text.
- Ctrl+Shift+V: select; D: diamond; H: hand; M: frame; K: laser; J: lasso; X: draw shape; N: sticky note; G: bucket fill.
- With the ink overlay focused: V/1 selects, R/2 rectangle, D/3 diamond, O/4 ellipse, A/5 arrow, L/6 line, P/X/7 pen, T/8 text, 9 image, E/0 eraser, H hand, F frame, K laser, N sticky note, B bucket fill, Shift+X draw shape.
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

On Sway and Hyprland, native layer shell is selected automatically. Use
`--backend=x11` to explicitly select XWayland instead.

## Checks

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

### Wayland integration tests

Install GNOME Shell 50, Bun, GObject introspection for GTK4, Pycairo/Pillow, and D-Bus tools. Run the Cargo tests above first to produce the executable. These tests use a private headless GNOME session with XWayland disabled and leave your desktop alone:

```sh
python3 scripts/test-native-wayland.py
python3 scripts/test-native-wayland.py --two-monitors
```

Tests cover drawing, window placement, click-through, shortcuts, screenshots, and crash recovery. Artifacts go to the printed temporary directory, or to `--artifacts <new-empty-directory>`.

### X11 checks

Run the native integration test on a private X server with Xvfb, Openbox, and xcompmgr installed. The second command exercises your current X11/XWayland desktop and restores pointer position and focus afterward.

```sh
bun scripts/test-headless-x11.ts
# Requires Xvfb, Openbox, and xcompmgr.
# To exercise an existing X11 session instead:
cargo test --test native_x11 -- --ignored --nocapture
```

### Windows compilation

Build distributable Windows binaries on Windows with MSVC. GPUI compiles its Direct3D shaders there.

For a typecheck from Linux, GPUI supplies placeholder shaders in the debug profile:

```sh
cargo check --all-targets --locked --target x86_64-pc-windows-gnu
```

Cross-compiled Windows release builds require `GPUI_SHADERS_DIR` with shaders compiled from the pinned GPUI revision.

With the drawing overlay focused, Ctrl/Cmd+V pastes a clipboard image, SVG markup, or a copied image file at the pointer. The image picker also supports SVG and preserves its vector source for resizing.

Canvas text paste places each nonempty line as a separate text element. Ctrl/Cmd+Shift+V keeps the text in one element. Both wrap long lines to the available canvas width and can be undone in one step.

New text and sticky notes use bundled Excalifont. Older saved text retains its original native font when opened or edited.

Draw shape recognizes closed triangular sketches as editable three-sided polygons. Diamonds require a four-sided fit rather than just a similar bounding-box area.

## Known limitations

The native tools do not yet have complete Excalidraw interaction and visual parity.

- Elbow routing, advanced orbit/inside bindings, bound labels, object/grid snapping, and group editing remain unfinished.
- Image cropping, multiple-file paste, and Excalidraw element clipboard interchange are not implemented. GIF import uses its first decoded frame. Text paste still needs viewport-edge adjustment and original/unwrapped text metadata.
- Text supports Excalifont and legacy native fonts; the other upstream families, font picker, browser-equivalent fallback/shaping, and full sticky-note fitting/date-footer behavior remain unfinished.
- Lasso still needs exact curve intersection and overlap mode. Group-aware selection/frame membership and editable frame names remain incomplete.
- Bucket fill still needs full occlusion/clipping, curved boundaries, and restylable-region matching. Arrangement input is limited to 2,048 segments.
- Text/rotated resize flips, exact handle visibility/placement, automatic-shape trail fidelity, remaining modifier combinations, and the full property panel are incomplete.
- Native drawing and inline text editing still require Linux/Windows visual verification; unit and reference tests do not establish full desktop behavior.
