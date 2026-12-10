# Velx

A screen drawing overlay for Linux, macOS, and Windows, built in Rust with GPUI.

## Requirements

- Linux: a Wayland compositor with `zwlr_layer_shell_v1` (such as Sway, Hyprland, or KDE Plasma), GNOME 50 + the extension below, or X11/XWayland.
- macOS: Xcode with the Metal Toolchain to build. Screenshots require macOS 14 or newer and Screen Recording permission.
- Windows: Windows 10 or 11.
- Vulkan graphics on Linux; Direct3D 11 on Windows. Rust 1.100+ to build.

See the [setup guide](docs/guide.md#setup) for Linux dependencies and Wayland portal configuration.

See [builds and releases](docs/releases.md) for CI artifacts and publishing a version to Forgejo.

## GNOME extension

Package and install from the repo root:

```sh
mkdir -p dist
gnome-extensions pack --force --out-dir=dist gnome-extension/epic-pen-rust@local
gnome-extensions install --force dist/epic-pen-rust@local.shell-extension.zip
```

After the first install, log out and back in, then:

```sh
gnome-extensions enable epic-pen-rust@local
```

Update the app and extension together.

## Run

```sh
cargo run --locked
```

On macOS, install the Metal Toolchain with `xcodebuild -downloadComponent MetalToolchain` if Xcode reports it missing.

Wayland is selected automatically in a Wayland session. Use `--backend=x11` for X11/XWayland.
Compatible Wayland compositors use GPUI's native layer shell support automatically;
`--backend=layer-shell` explicitly requires it. No GTK dependency or GNOME extension
is needed on this path. See the [layer shell notes](docs/guide.md#layer-shell) for current limitations.

## Use

Select **Pen**, **Highlighter**, a shape, or **Eraser** to annotate. Select the **Pointer** tool or right-click to interact with other apps.
**Show / hide marks** toggles visibility. **Shift-click Eraser** clears every display; Undo restores them.
Use **Shapes** for shape drawing and **Toolbox** for selection, text, images, and other tools. The menu contains fade timing, backgrounds, and cursor highlighting. The color popout offers swatches and **Custom color…**. Screenshots save to `screenshots/` by default.

See [tools and shortcuts](docs/guide.md#usage) for more.


## Monorepo commands

This app lives in `apps/desktop`. From the monorepo root:

```sh
bun run dev:desktop
bun run build:desktop
bun run check:desktop
bun run test:desktop
```

Cargo commands in this guide run from `apps/desktop`. Cargo keeps build artifacts
in its ignored `target/` directory. The desktop source is included in this repository;
no separate checkout or symlink is required.

## Rust code quality

Formatting and lint policy follow
[`chrono/rust_template`](https://forgejo.disilla.org/chrono/rust_template)
(revision `30505278e5dda169f0c607c11c224427ef904fb7`). Formatting uses rustfmt
defaults; `clippy.toml` sets complexity and size thresholds, while `Cargo.toml`
enables the Rust and Clippy lints. The same rules apply to tests.
Documentation is encouraged where it explains behavior, but missing item docs
and missing `# Errors` or `# Panics` sections do not fail lint checks.
Numeric literal fallback, reference-counted clone spelling, and similar names
are unrestricted. Complexity and function-length thresholds are 20 and 150.
Tests may unwrap, expect, panic, compare floats exactly, and use numeric fixtures.
Production exceptions are scoped to individual functions with reasons, including
pixel conversions, exact cache keys, required startup resources, and intact
UI builders or upstream stroke algorithms.

From this directory, run:

```sh
cargo fmt --all
cargo clippy --all-targets --locked -- -D warnings
cargo check --all-targets --locked
cargo test --all-targets --locked
```

The existing `bun run check:desktop` command and Forgejo lint workflow enforce
formatting and lint rules. No Git hooks are installed.
