#!/usr/bin/env python3
"""Run the X11 smoke test inside a private GNOME/XWayland session."""
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

spec = importlib.util.spec_from_file_location('native', Path(__file__).with_name('test-native-wayland.py'))
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)
directory = Path(tempfile.mkdtemp(prefix='epic-x11-'))
source = directory / 'probe-extension'
shutil.copytree(native.ROOT / 'gnome-extension/epic-pen-rust@local', source)
f = source / 'extension.js'
f.write_text(f.read_text().replace('connected: this._client !== null,', "connected: this._client !== null, xdisplay: GLib.getenv('DISPLAY'), xauthority: GLib.getenv('XAUTHORITY'),"))
with native.Session(directory, native.ROOT / 'target/debug/velx', with_input=False, with_x11=True, extension_source=source) as session:
    status = session.status()
    assert status['xdisplay'], 'Private compositor did not expose an XWayland display'
    env = session.env | {'DISPLAY': status['xdisplay'], 'XDG_SESSION_TYPE': 'x11',
                         'EPIC_PEN_ARTIFACT_DIR': str(native.ROOT / 'artifacts')}
    env.pop('WAYLAND_DISPLAY', None)
    if status['xauthority']:
        env['XAUTHORITY'] = status['xauthority']
    session.call('org.gnome.Shell', '/org/gnome/Shell', 'org.freedesktop.DBus.Properties',
        'Set', '(ssv)', ('org.gnome.Shell', 'OverviewActive', native.GLib.Variant('b', False)))
    result = subprocess.run(['cargo', 'test', '--test', 'native_x11', '--locked', '--', '--ignored', '--nocapture'],
                            cwd=native.ROOT, env=env)
    raise SystemExit(result.returncode)
