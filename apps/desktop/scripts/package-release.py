#!/usr/bin/env python3
"""Package an existing optimized binary; never invokes Cargo."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent.parent
TARGETS = {
    "linux-x86_64": ("x86_64-unknown-linux-gnu", "velx"),
    "windows-x86_64": ("x86_64-pc-windows-msvc", "velx.exe"),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", nargs="?", choices=TARGETS)
    parser.add_argument("--check-version", action="store_true")
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    if args.check_version:
        tag = os.environ.get("RELEASE_TAG")
        if tag != f"v{version}":
            parser.error(f"release tag {tag!r} must match Cargo.toml: v{version}")
        return
    if not args.platform:
        parser.error("platform is required when packaging")

    target, executable = TARGETS[args.platform]
    binary = ROOT / "target" / target / "release" / executable
    if not binary.is_file():
        parser.error(f"missing release binary: {binary}")
    output = ROOT / "dist" / "release"
    output.mkdir(parents=True, exist_ok=True)
    name = f"velx-{version}-{args.platform}"
    assets = []
    with tempfile.TemporaryDirectory() as temporary:
        bundle = Path(temporary) / name
        bundle.mkdir()
        shutil.copy2(binary, bundle / executable)
        for filename in ("README.md", "THIRD_PARTY_NOTICES.md"):
            shutil.copy2(ROOT / filename, bundle / filename)
        (bundle / "docs").mkdir()
        shutil.copy2(ROOT / "docs" / "guide.md", bundle / "docs" / "guide.md")
        font_notices = bundle / "assets" / "fonts"
        font_notices.mkdir(parents=True)
        for filename in ("Excalifont-OFL.txt", "Excalifont-provenance.json"):
            shutil.copy2(ROOT / "assets" / "fonts" / filename, font_notices / filename)
        if args.platform.startswith("linux"):
            (bundle / executable).chmod(0o755)
            shutil.copytree(ROOT / "data", bundle / "data")
            archive = output / f"{name}.tar.gz"
            with tarfile.open(archive, "w:gz") as packed:
                packed.add(bundle, arcname=name)
            extension = output / "epic-pen-rust@local.shell-extension.zip"
            source = ROOT / "gnome-extension" / "epic-pen-rust@local"
            with zipfile.ZipFile(extension, "w", zipfile.ZIP_DEFLATED) as packed:
                for file in sorted(source.rglob("*")):
                    if file.is_file():
                        packed.write(file, file.relative_to(source).as_posix())
            assets.append(extension)
        else:
            archive = output / f"{name}.zip"
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as packed:
                for file in sorted(bundle.rglob("*")):
                    if file.is_file():
                        packed.write(file, file.relative_to(bundle.parent).as_posix())
        assets.append(archive)

    checksums = output / f"SHA256SUMS-{args.platform}"
    with checksums.open("w", newline="\n") as checksum_file:
        for asset in sorted(assets):
            with asset.open("rb") as contents:
                digest = hashlib.file_digest(contents, "sha256").hexdigest()
            checksum_file.write(f"{digest}  {asset.name}\n")
    print(f"Packaged {args.platform} into {output}")


if __name__ == "__main__":
    main()
