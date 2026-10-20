#!/usr/bin/env python3
"""Check overlay dragging without GNOME tiling previews in a private compositor."""
import argparse
import importlib.util
import json
from pathlib import Path
import shutil
import tempfile
import time

spec = importlib.util.spec_from_file_location('native_wayland', Path(__file__).with_name('test-native-wayland.py'))
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


def run(directory, binary):
    extension = directory / 'probe-extension'
    shutil.copytree(native.ROOT / 'gnome-extension/epic-pen-rust@local', extension)
    source = extension / 'extension.js'
    js = source.read_text().replace('    this._signals = [];', '''    this._signals = [];
    this._overlayTilePreviews = 0;
    this._signals.push([global.window_manager,
      global.window_manager.connect('show-tile-preview', (_wm, window) => {
        if (this._policyForWindow(window)) this._overlayTilePreviews++;
      })]);''', 1)
    js = js.replace('layoutPasses: this._layoutPasses,',
                    '''overlayTilePreviews: this._overlayTilePreviews,
        toolbarIsUtility: this._probeToolbar?.get_window_type() === Meta.WindowType.UTILITY,
        toolbarCanMaximize: this._probeToolbar?.can_maximize(),
        layoutPasses: this._layoutPasses,''')
    js = js.replace('if (policy) this._tracked.set(policy.token, window);',
                    '''if (policy) this._tracked.set(policy.token, window);
    if (policy?.role === 'toolbar') this._probeToolbar = window;''')
    js = js.replace('<method name="Close"/>', '<method name="TestRelease"/><method name="Close"/>')
    js = js.replace('  CloseAsync(_params, invocation) {', '''  TestReleaseAsync(_params, invocation) {
    this._release();
    invocation.return_value(null);
  }

  CloseAsync(_params, invocation) {''')
    source.write_text(js)
    with native.Session(directory, binary, extension_source=extension) as session:
        session.key(1, True)
        session.key(1, False)
        session.start([str(binary), '--backend=wayland'], 'app')
        time.sleep(2)
        session.screenshot('startup')
        session.click(843, 54)
        native.wait_for(lambda: len(session.status()['windows']) == 3,
                        'Overlay windows did not appear')
        time.sleep(2)
        toolbar = next(w for w in session.status()['windows'] if w['role'] == 'toolbar')
        if toolbar['width'] > 400:
            session.click(toolbar['x'] + 45, toolbar['y'] + 28)
        def collapsed_toolbar():
            toolbar = next(w for w in session.status()['windows'] if w['role'] == 'toolbar')
            return toolbar if toolbar['width'] < 400 else None
        original = native.wait_for(collapsed_toolbar, 'Toolbar did not collapse')
        previews = []
        for name, x, y in [('left', 0, 400), ('right', 1279, 400), ('top', 600, 0)]:
            toolbar = next(w for w in session.status()['windows'] if w['role'] == 'toolbar')
            session.move(toolbar['x'] + 14, toolbar['y'] + 28)
            session.button(True)
            for step in range(1, 21):
                session.move(toolbar['x'] + 14 + (x-toolbar['x']-14)*step/20,
                             toolbar['y'] + 28 + (y-toolbar['y']-28)*step/20)
            time.sleep(.5)
            session.screenshot(f'drag-{name}')
            previews.append(session.status()['overlayTilePreviews'])
            print(json.dumps({'edge': name, 'preview_requests': previews[-1]}), flush=True)
            session.button(False)
            moved = next(w for w in session.status()['windows'] if w['role'] == 'toolbar')
            assert (moved['width'], moved['height']) == (original['width'], original['height']), moved
            assert (moved['x'], moved['y']) != (toolbar['x'], toolbar['y']), 'Toolbar no longer moves'
            session.drag(moved['x'] + 14, moved['y'] + 28, 300, 250)
        print(json.dumps({'preview_requests_at_edges': previews}), flush=True)
        assert not any(previews), 'GNOME suggests tiling while dragging the overlay'
        status = session.status()
        assert status['toolbarIsUtility'] and not status['toolbarCanMaximize'], status
        session.shell('TestRelease')
        status = session.status()
        assert not status['toolbarIsUtility'] and status['toolbarCanMaximize'], 'Original toolbar type was not restored'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=native.ROOT / 'target/debug/velx')
    args = parser.parse_args()
    directory = Path(tempfile.mkdtemp(prefix='epic-overlay-drag-'))
    print(f'Artifacts: {directory}', flush=True)
    run(directory, args.binary.resolve())
