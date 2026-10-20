# Velx

A screen drawing overlay for Linux and Windows, built in Rust with GPUI-CE.

## Requirements

- Linux: GNOME 50 + the extension below for native Wayland, or X11/XWayland.
- Windows: Windows 10 or 11.
- Vulkan graphics on Linux; Direct3D 12 on Windows. Rust 1.95+ to build.
- Native KDE, Sway, and Hyprland support is not implemented.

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

Wayland is selected automatically in a Wayland session. Use `--backend=x11` for X11/XWayland.

## Use

Select **Pen**, **Highlighter**, a shape, or **Eraser** to annotate. Select the **Pointer** tool or right-click to interact with other apps.
**Show / hide marks** toggles visibility. **Clear marks** clears every display; Undo restores them.
Use **More tools** for fade timing, backgrounds, and cursor highlighting. The color popout offers swatches and **Custom color…**. Screenshots save to `screenshots/` by default.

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
