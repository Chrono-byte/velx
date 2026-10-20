# Builds and releases

The repository-root `.forgejo/workflows/build.yml` uses Rust 1.95.0 in a shared
Linux/Windows x86_64 matrix. Pushes to `main`, version tags, and manual dispatches
build and package release binaries. Only `v*` tag pushes publish a Forgejo Release.
Tests are disabled in CI. Pull requests currently run setup only; the workflow
does not run rustfmt or Clippy.

New pushes cancel older runs for the same branch or pull request. Tag runs are
exempt from cancellation. Download packages from the workflow's `linux-x86_64`
and `windows-x86_64` artifacts.

Release builds cache compiled dependencies separately from earlier check-only
runs. Pull requests do not restore or save this cache. A new cache key, toolchain,
or dependency configuration can require a cold build before later runs benefit.
The `timings-linux-x86_64` and `timings-windows-x86_64` artifacts contain Cargo's
HTML compilation reports for identifying slow crates and limited parallelism.

Windows initializes the pinned GPUI Windows backend directly with default features
disabled. This avoids the platform wrapper re-enabling unused image codecs such
as AVIF, EXR, and TIFF. PNG screenshots and the Windows application manifest remain
enabled.

## Runners

- `ci`: the existing x86_64 Fedora runner, with permission to install DNF packages.
- `windows-msvc`: a native Windows x86_64 runner with Visual Studio C++ Build Tools,
  Windows SDK (including the Direct3D shader compiler), rustup, Git, Node.js 24,
  PowerShell, and Python 3.11+ available as `python`. Set the Forgejo Actions
  variable `WINDOWS_RUNNER` to use a different runner label.

Enable repository Actions and register both runners with access to this repository.
Windows releases must compile with MSVC; the Linux check-only shader override
`GPUI_RENDER_ALLOW_MISSING_DXBC` must not be set on the Windows runner.

## Publish a version

Set the package version in `Cargo.toml`, commit it with the changes to release,
then push a matching tag:

```sh
git tag v0.1.0
git push origin v0.1.0
```

The tag must exactly equal `v` plus the Cargo package version. For prereleases,
use a Cargo version such as `0.2.0-rc.1` and tag `v0.2.0-rc.1`.

After both platform builds pass, the workflow creates a Forgejo Release using the
automatic repository token. No personal access token is needed. Tags containing
`-` become prereleases. Manual dispatches create build artifacts only.

Release assets:

- `velx-<version>-linux-x86_64.tar.gz`, containing `velx`, the desktop entry,
  setup guide, and third-party notices.
- `velx-<version>-windows-x86_64.zip`, containing `velx.exe`, the setup guide,
  and third-party notices.
- `epic-pen-rust@local.shell-extension.zip`, the matching GNOME companion.
- `SHA256SUMS`, covering all three downloads.

Linux builds dynamically link system libraries from the Fedora runner; these
archives are not universal static Linux binaries. Install the dependencies in
the setup guide and use a distribution with compatible glibc and system libraries.

The release action does not overwrite existing releases. If publication fails,
inspect the release for a partial draft before retrying; remove that failed draft
first. Keep successfully published tags and assets immutable.

To package existing local release binaries without rebuilding:

```sh
python3 scripts/package-release.py linux-x86_64
# On Windows:
python scripts/package-release.py windows-x86_64
```

The script reads binaries from `target/<target-triple>/release/` and writes to
`dist/release/`. CI starts from a clean checkout; clear this output directory
before packaging a different version locally.
