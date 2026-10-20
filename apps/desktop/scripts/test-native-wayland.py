#!/usr/bin/env python3
"""Black-box GNOME Wayland checks in a private headless compositor (never the live desktop)."""
import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time

import gi
from gi.repository import Gio, GLib

ROOT = Path(__file__).resolve().parent.parent
BRIDGE_PATH = '/org/gnome/Shell/Extensions/EpicPenRust'
BRIDGE_IFACE = 'org.gnome.Shell.Extensions.EpicPenRust1'


def wait_for(check, message, timeout=12):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = check()
        if value:
            return value
        time.sleep(.1)
    raise AssertionError(message)


def probe(path):
    gi.require_version('Gtk', '4.0')
    from gi.repository import Gtk
    app = Gtk.Application(application_id='local.epicpen.WaylandProbe')
    def activate(app):
        window = Gtk.ApplicationWindow(application=app, title='Wayland test target')
        area = Gtk.DrawingArea()
        def draw(_area, context, _width, _height):
            context.set_source_rgb(.9, .9, .9)
            context.paint()
        area.set_draw_func(draw)
        gesture = Gtk.GestureClick()
        def clicked(*_):
            with path.open('a') as stream:
                stream.write('click\n')
        gesture.connect('released', clicked)
        area.add_controller(gesture)
        window.set_child(area)
        window.fullscreen()
        window.present()
        GLib.timeout_add_seconds(1, lambda: (print(f"probe mapped={window.get_mapped()} active={window.is_active()} size={window.get_width()}x{window.get_height()}", flush=True), False)[1])
    app.connect('activate', activate)
    app.run([])


class Session:
    def __init__(self, directory, binary, two_monitors=False, with_input=True, extension_source=None, with_x11=False):
        self.directory = directory
        self.binary = binary
        self.two_monitors = two_monitors
        self.with_x11 = with_x11
        self.with_input = with_input
        self.extension_source = extension_source or ROOT / 'gnome-extension/epic-pen-rust@local'
        self.processes = []
        self.env = os.environ.copy()
        self.env.pop('DISPLAY', None)
        self.env.pop('SESSION_MANAGER', None)
        self.env.update(XDG_DATA_HOME=str(directory / 'data'),
                        XDG_CONFIG_HOME=str(directory / 'config'),
                        XDG_CACHE_HOME=str(directory / 'cache'),
                        GSETTINGS_BACKEND='keyfile', XDG_SESSION_TYPE='wayland',
                        GDK_BACKEND='wayland', GTK_A11Y='none', XDG_CURRENT_DESKTOP='GNOME', WAYLAND_DISPLAY=f'epic-pen-test-{os.getpid()}')

    def start(self, argv, name):
        log = (self.directory / f'{name}.log').open('w')
        try:
            process = subprocess.Popen(argv, env=self.env, cwd=self.directory,
                                       stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        finally:
            log.close()
        self.processes.append(process)
        return process

    def call(self, destination, path, interface, method, signature=None, args=()):
        result = self.connection.call_sync(destination, path, interface, method,
                  GLib.Variant(signature, args) if signature else None,
                  None, Gio.DBusCallFlags.NONE, 5000, None)
        return result.unpack() if result else ()

    def shell(self, method, signature=None, args=()):
        return self.call('org.gnome.Shell', BRIDGE_PATH, BRIDGE_IFACE, method, signature, args)

    def status(self):
        return json.loads(self.shell('Status')[0])

    def __enter__(self):
        try:
            return self.setup()
        except BaseException:
            self.__exit__()
            raise

    def setup(self):
        self.bus = subprocess.Popen(['dbus-daemon', '--session', '--nofork', '--print-address=1'],
                    stdout=subprocess.PIPE, stderr=(self.directory / 'bus.log').open('w'),
                    text=True, start_new_session=True, env=self.env)
        self.processes.append(self.bus)
        address = self.bus.stdout.readline().strip()
        assert address.startswith('unix:'), 'Private D-Bus failed to start'
        self.env['DBUS_SESSION_BUS_ADDRESS'] = address
        os.environ['DBUS_SESSION_BUS_ADDRESS'] = address
        self.connection = Gio.DBusConnection.new_for_address_sync(address,
            Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
            None, None)
        extension = self.directory / 'data/gnome-shell/extensions/epic-pen-rust@local'
        shutil.copytree(self.extension_source, extension)
        for key, value in [('enabled-extensions', "['epic-pen-rust@local']"),
                           ('welcome-dialog-last-shown-version', "'50'")]:
            subprocess.run(['gsettings', 'set', 'org.gnome.shell', key, value], env=self.env, check=True)
        subprocess.run(['gsettings', 'set', 'org.gnome.desktop.notifications', 'show-banners', 'false'], env=self.env, check=True)
        subprocess.run(['gsettings', 'set', 'org.gnome.shell.keybindings', 'show-screenshot-ui', '[]'], env=self.env, check=True)
        applications = self.directory / 'data/applications'
        applications.mkdir(parents=True, exist_ok=True)
        (applications / 'org.epicpen.EpicPen.desktop').write_text((ROOT / 'data/org.epicpen.EpicPen.desktop').read_text().replace('Exec=velx', f'Exec={self.binary}'))
        portals = self.directory / 'config/xdg-desktop-portal'
        portals.mkdir(parents=True, exist_ok=True)
        (portals / 'portals.conf').write_text('[preferred]\ndefault=gnome\n')
        self.start(['gnome-shell', '--headless'] + ([] if self.with_x11 else ['--no-x11']) + ['--wayland',
                    f"--wayland-display={self.env['WAYLAND_DISPLAY']}", '--virtual-monitor=1280x800'] + (['--virtual-monitor=960x600'] if self.two_monitors else []), 'shell')
        def ready():
            try:
                return self.status()['monitors']
            except GLib.Error:
                return False
        wait_for(ready, 'GNOME bridge did not load', 20)
        self.start(['/usr/libexec/xdg-desktop-portal-gnome'], 'portal-gnome')
        self.start(['/usr/libexec/xdg-desktop-portal'], 'portal')
        if not self.with_input:
            return self
        self.remote = self.call('org.gnome.Mutter.RemoteDesktop', '/org/gnome/Mutter/RemoteDesktop',
                                'org.gnome.Mutter.RemoteDesktop', 'CreateSession')[0]
        session_id = self.call('org.gnome.Mutter.RemoteDesktop', self.remote,
            'org.freedesktop.DBus.Properties', 'Get', '(ss)',
            ('org.gnome.Mutter.RemoteDesktop.Session', 'SessionId'))[0]
        cast = self.call('org.gnome.Mutter.ScreenCast', '/org/gnome/Mutter/ScreenCast',
            'org.gnome.Mutter.ScreenCast', 'CreateSession', '(a{sv})',
            ({'remote-desktop-session-id': GLib.Variant('s', session_id)},))[0]
        self.monitor_streams = []
        for monitor in self.status()['monitors']:
            stream = self.call('org.gnome.Mutter.ScreenCast', cast,
                'org.gnome.Mutter.ScreenCast.Session', 'RecordMonitor', '(sa{sv})',
                (monitor['key'].split(':')[0], {}))[0]
            self.monitor_streams.append((monitor, stream))
        self.stream = next(stream for monitor, stream in self.monitor_streams if monitor['primary'])
        self.input('Start')
        self.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
                  'RequestName', '(su)', ('org.gnome.SettingsDaemon.MediaKeys', 0))
        return self

    def input(self, method, signature=None, args=()):
        return self.call('org.gnome.Mutter.RemoteDesktop', self.remote,
                         'org.gnome.Mutter.RemoteDesktop.Session', method, signature, args)

    def key(self, keycode, pressed):
        self.input('NotifyKeyboardKeycode', '(ub)', (keycode, pressed))
        time.sleep(.04)

    def shortcut(self, keycode):
        # Linux input-event codes: Ctrl, Shift, and the requested physical key.
        for code in [29, 42, keycode]:
            self.key(code, True)
        for code in [keycode, 42, 29]:
            self.key(code, False)
        time.sleep(.35)

    def motion(self, x, y):
        monitor, stream = next((monitor, stream) for monitor, stream in self.monitor_streams
                               if monitor['x'] <= x < monitor['x'] + monitor['width']
                               and monitor['y'] <= y < monitor['y'] + monitor['height'])
        self.input('NotifyPointerMotionAbsolute', '(sdd)',
                   (stream, float(x - monitor['x']), float(y - monitor['y'])))

    def move(self, x, y):
        self.motion(x, y)
        time.sleep(.1)

    def button(self, pressed):
        self.input('NotifyPointerButton', '(ib)', (272, pressed))
        time.sleep(.07)

    def click(self, x, y):
        self.move(x, y)
        self.button(True)
        self.button(False)
        time.sleep(.2)

    def drag(self, x, y, end_x, end_y):
        self.move(x, y)
        self.button(True)
        for step in range(1, 21):
            self.motion(x+(end_x-x)*step/20, y+(end_y-y)*step/20)
            time.sleep(.025)
        self.button(False)
        time.sleep(.3)

    def screenshot(self, name):
        from PIL import Image
        path = self.directory / f'{name}.png'
        success, _ = self.call('org.gnome.Shell', '/org/gnome/Shell/Screenshot',
            'org.gnome.Shell.Screenshot', 'Screenshot', '(bbs)', (False, False, str(path)))
        assert success, 'Independent screenshot failed'
        return Image.open(path).convert('RGB')

    def __exit__(self, *_):
        for process in reversed(self.processes):
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
                try:
                    process.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    process.wait()
        if hasattr(self, 'connection') and not self.connection.is_closed():
            self.connection.close_sync(None)


def run(session):
    from PIL import Image, ImageChops
    clicks = session.directory / 'clicks.txt'
    session.start([sys.executable, str(Path(__file__).resolve()), '--probe', str(clicks)], 'probe')
    time.sleep(2)
    session.key(1, True)
    session.key(1, False)
    session.click(700, 400)
    session.screenshot('probe-before-app')
    app = session.start([str(session.binary), '--backend=wayland'], 'app')
    time.sleep(2)
    session.screenshot('portal-shortcut-permission')
    session.click(843, 54)
    def shortcuts_ready():
        try:
            state = json.loads(session.call('org.epicpen.EpicPen', '/org/epicpen/EpicPen', 'org.epicpen.EpicPen', 'Status')[0])
            assert not state['errors'], state
            return len(state['bound']) == 26
        except GLib.Error:
            return False
    wait_for(shortcuts_ready, 'Portal shortcut permission was not granted')
    expected_windows = 4 if session.two_monitors else 3
    status = wait_for(lambda: (s if len((s := session.status())['windows']) == expected_windows else None),
                      'Native app did not create toolbar, controls, and ink windows')
    time.sleep(2)
    status = session.status()
    def cpu_time():
        fields = Path(f'/proc/{app.pid}/stat').read_text().split()
        return (int(fields[13]) + int(fields[14])) / os.sysconf('SC_CLK_TCK')
    idle_cpu_before = cpu_time()
    time.sleep(.5)
    idle_cpu_seconds = cpu_time() - idle_cpu_before
    idle = session.status()
    assert idle['layoutPasses'] == status['layoutPasses'], 'Idle bridge continues scanning/layout work'
    assert not idle['cursorTracking'], 'Pointer sampling is active with the halo disabled'
    assert all(w['native'] and w['above'] for w in status['windows']), status
    assert all('title' not in w for w in status['windows']), 'Bridge status exposes title-based window identity'
    assert {w['role'] for w in status['windows']} == {'toolbar', 'monitor_overlay', 'panel'}, status
    assert len([w for w in status['windows'] if w['role'] == 'panel']) == 1, status
    assert all(w['token'].startswith('epw-') for w in status['windows']), status
    assert len({w['token'] for w in status['windows']}) == len(status['windows']), status
    assert len({m['key'] for m in status['monitors']}) == len(status['monitors'])
    for monitor in status['monitors']:
        ink = next(w for w in status['windows'] if w['role'] == 'monitor_overlay' and w['x'] == monitor['x'] and w['y'] == monitor['y'])
        assert all(ink[k] == monitor[k] for k in ['x', 'y', 'width', 'height']), ink
    session.shortcut(3)
    before = len(clicks.read_text().splitlines()) if clicks.exists() else 0
    session.click(900, 600)
    wait_for(lambda: clicks.exists() and len(clicks.read_text().splitlines()) > before,
             'Pointer tool did not pass input to the native GTK app')
    toolbar = next(w for w in status['windows'] if w['role'] == 'toolbar')
    toolbar_box = (toolbar['x'], toolbar['y'], toolbar['x']+toolbar['width'], toolbar['y']+toolbar['height'])
    subprocess.run(['gsettings','set','org.gnome.desktop.notifications','show-banners','true'], env=session.env, check=True)
    baseline = session.screenshot('native-baseline')
    assert ImageChops.difference(baseline, session.screenshot('native-toolbar-check')).getbbox() is None
    panel_capture = 0
    def open_panel():
        nonlocal panel_capture
        time.sleep(.3)
        panel_capture += 1
        image = session.screenshot(f'native-popout-{panel_capture}')
        x, y = toolbar['x'], toolbar['y']+toolbar['height']+8
        assert ImageChops.difference(baseline,image).crop((x,y,x+200,y+50)).getbbox(), 'Popout did not appear directly below the toolbar'
        return {'x':x,'y':y}
    session.click(toolbar['x']+280,toolbar['y']+28)
    size_panel = open_panel()
    time.sleep(1)
    size_image = session.screenshot('native-compact-size-popout')
    assert not ImageChops.difference(baseline,size_image).crop((500,32,1000,200)).getbbox(), 'Opening a popout triggers a GNOME ready notification'
    x, y = size_panel['x'], size_panel['y']
    assert ImageChops.difference(baseline,size_image).crop((x,y,x+352,y+88)).getbbox(), 'Stroke-size popout is missing'
    assert not ImageChops.difference(baseline,size_image).crop((x,y+90,x+390,y+420)).getbbox(), 'Stroke-size popout still has an oversized empty pane'
    count = len(clicks.read_text().splitlines())
    session.click(x+410,y+40)
    wait_for(lambda: len(clicks.read_text().splitlines()) > count,
             'Transparent space beside the popout blocks desktop clicks')
    session.click(x+180,y+58)
    session.click(toolbar['x']+280,toolbar['y']+28)
    time.sleep(1)
    reopened = session.screenshot('native-reopened-popout')
    assert not ImageChops.difference(baseline,reopened).crop((500,32,1000,200)).getbbox(), 'Reopening a popout triggers a GNOME ready notification'
    subprocess.run(['gsettings','set','org.gnome.desktop.notifications','show-banners','false'], env=session.env, check=True)
    session.drag(toolbar['x']+14,toolbar['y']+28,950,750)
    time.sleep(.3)
    wait_for(lambda: any(w['role'] == 'panel' for w in session.status()['windows']), 'Dragging removed the reusable controls surface')
    dismissed = session.screenshot('native-popout-dismissed-by-drag')
    assert not ImageChops.difference(baseline,dismissed).crop((size_panel['x'],size_panel['y'],size_panel['x']+352,size_panel['y']+88)).getbbox(), 'Dragging did not dismiss the popout content'
    edge_bar = next(w for w in session.status()['windows'] if w['role'] == 'toolbar')
    session.click(edge_bar['x']+280,edge_bar['y']+28)
    time.sleep(.4)
    edge_image = session.screenshot('native-edge-size-popout')
    monitor = next(m for m in session.status()['monitors'] if m['primary'])
    edge_x = edge_bar['x']-352  # GPUI switches the horizontal anchor at the edge.
    edge_y = edge_bar['y']-8-88
    assert edge_y >= monitor['y'], 'Edge popout cannot fit above the bar'
    assert ImageChops.difference(baseline,edge_image).crop((edge_x,edge_y,edge_x+352,edge_y+88)).getbbox(), 'Popout did not flip above the bottom edge'
    session.screenshot('native-edge-popout-open')
    session.click(edge_x+180,edge_y+58)
    wait_for(lambda: any(w['role'] == 'panel' for w in session.status()['windows']), 'Selecting from the edge popout removed the reusable controls surface')
    edge_closed = session.screenshot('native-edge-popout-closed')
    assert not ImageChops.difference(dismissed,edge_closed).crop((edge_x,edge_y,edge_x+352,edge_y+88)).getbbox(), 'Selecting from the edge popout did not close its content'
    session.drag(edge_bar['x']+14,edge_bar['y']+28,toolbar['x']+14,toolbar['y']+28)
    time.sleep(.3)
    toolbar = next(w for w in session.status()['windows'] if w['role'] == 'toolbar')
    toolbar_box = (toolbar['x'],toolbar['y'],toolbar['x']+toolbar['width'],toolbar['y']+toolbar['height'])
    baseline = session.screenshot('native-baseline-after-edge-check')
    def toggle_halo():
        session.click(toolbar['x']+430, toolbar['y']+28)
        menu = open_panel()
        session.screenshot('native-menu')
        session.click(menu['x']+65, menu['y']+224)
    toggle_halo()
    wait_for(lambda: session.status()['cursorTracking'], 'Enabling the halo did not start cursor updates')
    session.shortcut(3)
    session.move(700, 400)
    time.sleep(.2)
    halo_first = session.screenshot('native-halo-first')
    assert ImageChops.difference(baseline, halo_first).crop((670, 370, 730, 430)).getbbox(), 'Halo did not appear at the global pointer'
    session.move(900, 500)
    time.sleep(.2)
    halo_moved = session.screenshot('native-halo-moved')
    assert not ImageChops.difference(baseline, halo_moved).crop((670, 370, 730, 430)).getbbox(), 'Halo did not leave its previous position'
    assert ImageChops.difference(baseline, halo_moved).crop((870, 470, 930, 530)).getbbox(), 'Pointer motion did not wake the halo overlay'
    toggle_halo()
    wait_for(lambda: not session.status()['cursorTracking'], 'Disabling the halo did not stop pointer sampling')
    session.shortcut(3)
    for attempt in range(5):
        session.shortcut(3)
        count = len(clicks.read_text().splitlines())
        session.click(toolbar['x']+120, toolbar['y']+28)
        session.drag(700,400,900,500)
        assert len(clicks.read_text().splitlines()) == count, f'Pen selection still passes clicks through ({attempt})'
        direct = session.screenshot(f'native-direct-pen-{attempt}')
        assert ImageChops.difference(baseline,direct).crop((680,380,930,530)).getbbox(), 'Selecting Pen from Pointer did not draw'
        session.shortcut(7)
    count = len(clicks.read_text().splitlines())
    session.shortcut(4)
    session.screenshot('after-shortcut')
    session.drag(700, 400, 900, 500)
    session.screenshot('after-drag')
    assert len(clicks.read_text().splitlines()) == count, 'Pen passed its gesture to the underlying app'
    drawn = session.screenshot('native-drawn')
    assert ImageChops.difference(baseline, drawn).crop((680, 380, 930, 530)).getbbox(), 'No visible native ink'
    session.shortcut(7)
    undone = session.screenshot('native-undone')
    assert not ImageChops.difference(baseline, undone).crop((680, 380, 930, 530)).getbbox(), 'Undo left ink behind'
    # Exercise each overlay's input and board, not just its window placement.
    for monitor in status['monitors']:
        x, y = monitor['x'] + 200, monitor['y'] + 220
        box = (x - 20, y - 20, x + 220, y + 120)
        before_monitor = session.screenshot(f"native-monitor-{monitor['id']}-before")
        session.drag(x, y, x + 200, y + 100)
        after_monitor = session.screenshot(f"native-monitor-{monitor['id']}-drawn")
        difference = ImageChops.difference(before_monitor, after_monitor)
        assert difference.crop(box).getbbox(), f"No ink on monitor {monitor['key']}"
        for other in status['monitors']:
            if other['key'] != monitor['key']:
                other_box = (other['x'], other['y'], other['x'] + other['width'], other['y'] + other['height'])
                assert not difference.crop(other_box).getbbox(), 'Drawing changed ink on another monitor'
        session.shortcut(7)
        after_undo = session.screenshot(f"native-monitor-{monitor['id']}-undone")
        assert not ImageChops.difference(before_monitor, after_undo).crop(box).getbbox(), 'Undo targeted the wrong monitor'
    # Long sections must compose as one translucent mark and commit without a jump.
    import math
    session.call('org.epicpen.EpicPen', '/org/epicpen/EpicPen', 'org.epicpen.EpicPen', 'Activate', '(s)', ('highlight',))
    session.move(800, 450)
    session.button(True)
    for i in range(1, 641):
        angle = i * math.tau / 320
        session.input('NotifyPointerMotionAbsolute', '(sdd)',
                      (session.stream, 800 + 180 * math.sin(angle), 450 + 100 * math.sin(2 * angle)))
        time.sleep(.002)
    time.sleep(.3)
    highlight_box = (550, 300, 1050, 600)
    active_highlight = session.screenshot('native-long-highlighter-active')
    session.button(False)
    time.sleep(.3)
    committed_highlight = session.screenshot('native-long-highlighter-committed')
    assert not ImageChops.difference(active_highlight, committed_highlight).crop(highlight_box).getbbox(), 'Committing the long stroke changed its preview'
    base_green = baseline.getpixel((800, 450))[1]
    highlight_crop = committed_highlight.crop(highlight_box)
    pixels = highlight_crop.get_flattened_data() if hasattr(highlight_crop, 'get_flattened_data') else highlight_crop.getdata()
    colored = [pixel for pixel in pixels
               if pixel[0] > pixel[1] + 30]
    assert len(colored) > 100, 'Long highlighter stroke is missing'
    assert min(pixel[1] for pixel in colored) >= base_green * .45, 'Highlighter section joins/self-intersections accumulated opacity'
    session.shortcut(7)
    assert not ImageChops.difference(baseline, session.screenshot('native-long-highlighter-undone')).crop(highlight_box).getbbox(), 'Undo did not remove the entire long stroke'
    session.call('org.epicpen.EpicPen', '/org/epicpen/EpicPen', 'org.epicpen.EpicPen', 'Activate', '(s)', ('text',))
    session.click(700,400)
    for code in [35,18,38,38,24]:
        session.key(code,True)
        session.key(code,False)
    session.key(29,True)
    session.key(28,True)
    session.key(28,False)
    session.key(29,False)
    time.sleep(.3)
    text_mark = session.screenshot('native-text-mark')
    assert ImageChops.difference(baseline,text_mark).crop((680,380,1000,550)).getbbox(), 'Text entry did not commit a visible mark'
    session.call('org.epicpen.EpicPen', '/org/epicpen/EpicPen', 'org.epicpen.EpicPen', 'Activate', '(s)', ('eraser',))
    session.drag(690,415,950,415)
    erased_text = session.screenshot('native-text-erased')
    assert not ImageChops.difference(baseline,erased_text).crop((680,380,1000,550)).getbbox(), 'Eraser missed the shaped text bounds'
    session.shortcut(7)
    restored_text = session.screenshot('native-text-undo')
    assert ImageChops.difference(baseline,restored_text).crop((680,380,1000,550)).getbbox(), 'Undo did not restore erased text'
    session.shortcut(7)
    session.shortcut(4)
    session.shortcut(33)
    session.move(700, 400)
    session.button(True)
    session.move(900, 500)
    time.sleep(2.2)
    active_fade = session.screenshot('native-active-fade')
    assert ImageChops.difference(baseline, active_fade).crop((680, 380, 930, 530)).getbbox(), 'Active fading stroke expired before collection'
    session.shortcut(3)
    collected_fade = session.screenshot('native-collected-fade')
    assert ImageChops.difference(baseline, collected_fade).crop((680, 380, 930, 530)).getbbox(), 'Tool switch expired the stroke instead of starting its fade'
    session.button(False)
    session.shortcut(7)
    session.shortcut(11)
    hidden = session.screenshot('native-hidden')
    assert ImageChops.difference(baseline, hidden).crop(toolbar_box).getbbox(), 'Ghost did not hide toolbar'
    session.shortcut(3)
    session.click(900, 600)
    session.shortcut(11)
    restored = session.screenshot('native-restored')
    assert ImageChops.difference(hidden, restored).crop(toolbar_box).getbbox(), 'Ghost did not restore toolbar'
    session.click(toolbar['x']+200, toolbar['y']+28)
    native_panel = open_panel()
    session.screenshot('native-shape-panel')
    session.click(native_panel['x']+28,native_panel['y']+25)
    closed = session.screenshot('native-shape-panel-closed')
    assert not ImageChops.difference(baseline,closed).crop((native_panel['x'],native_panel['y'],native_panel['x']+352,native_panel['y']+64)).getbbox(), 'Tool selection did not close its popout'
    session.key(99, True)
    session.key(99, False)
    time.sleep(.35)
    session.drag(900, 300, 1200, 500)
    session.screenshot('portal-capture-selection')
    session.key(28, True)
    session.key(28, False)
    saved = wait_for(lambda: list((session.directory / 'screenshots').glob('*.png')), 'Portal capture did not save a PNG')
    with Image.open(saved[0]) as image:
        assert image.size == (301, 201), image.size
        assert not ImageChops.difference(image.convert('RGB'), baseline.crop((900, 300, 1201, 501))).getbbox(), 'Saved capture has incorrect pixels or includes selection UI'
    action = session.start([str(session.binary), '--action=screenshot'], 'capture-command')
    assert action.wait(timeout=5) == 0, 'Compositor action command failed'
    time.sleep(.7)
    session.key(1, True)
    session.key(1, False)
    cancel_attempt = 0
    def toolbar_restored():
        nonlocal cancel_attempt
        cancel_attempt += 1
        image = session.screenshot(f'native-capture-cancelled-{cancel_attempt}')
        return image if ImageChops.difference(hidden,image).crop(toolbar_box).getbbox() else None
    cancelled = wait_for(toolbar_restored,'Cancelling the portal did not restore the toolbar',5)
    interface = session.call('org.gnome.Shell', BRIDGE_PATH, 'org.freedesktop.DBus.Introspectable', 'Introspect')[0]
    assert 'name="Capture"' not in interface, 'Screenshot API remains in the companion'
    foreign_policy = json.dumps({'token': 'epw-0123456789abcdef0123456789abcdef', 'role': 'toolbar',
        'placement': 'primary_toolbar', 'monitor': None, 'anchor': None, 'offset_y': None, 'stacking': 'above',
        'workspace': 'all', 'tasklist': 'hidden'})
    for method, signature, args in [('Close', None, ()), ('Configure', '(b)', (False,)),
            ('Register', '(s)', (foreign_policy,)), ('Open', '(s)', ('{"version":6}',))]:
        try:
            session.shell(method, signature, args)
        except GLib.Error as error:
            expected = 'Another Velx session' if method == 'Open' else 'does not own the Velx session'
            assert expected in str(error), error
        else:
            raise AssertionError(f'Foreign caller was allowed to {method}')
        assert session.status()['connected'], f'Rejected {method} disrupted the owner'
    app.kill()
    app.wait()
    wait_for(lambda: not session.status()['connected'], 'App crash did not release the bridge lease')
    app = session.start([str(session.binary)], 'app-restarted')
    wait_for(lambda: session.status()['connected'] and len(session.status()['windows']) == expected_windows,
             'App could not reclaim shortcuts after the previous owner crashed')
    time.sleep(1)
    session.shortcut(4)
    session.call('org.gnome.Shell.Extensions', '/org/gnome/Shell/Extensions',
        'org.gnome.Shell.Extensions', 'DisableExtension', '(s)', ('epic-pen-rust@local',))
    time.sleep(1)
    shell_log = (session.directory / 'shell.log').read_text()
    assert 'cannot be minimized' not in shell_log, 'GNOME could not minimize a companion surface during cleanup'
    before = len(clicks.read_text().splitlines())
    session.click(900, 600)
    wait_for(lambda: len(clicks.read_text().splitlines()) > before,
             'Companion loss left an invisible input-blocking overlay')
    assert app.poll() is None, 'App crashed after losing its companion'
    recovery = session.screenshot('native-bridge-lost')
    assert ImageChops.difference(hidden, recovery).crop(toolbar_box).getbbox(), 'Disconnected toolbar is hidden behind the fullscreen target'
    report = {'result': 'passed', 'idle_cpu_seconds_per_half_second': idle_cpu_seconds, 'native_windows': status['windows'],
          'checks': ['idle bridge sleeps', 'halo cursor events and sampling lifecycle', 'no XWayland / no DISPLAY', 'full-monitor placement', 'click-through to native GTK',
                     'global shortcuts over native focus', 'drawing and undo pixels on every monitor', 'per-monitor ink isolation', 'long-stroke commit stability and highlighter opacity', 'native text entry and erasure bounds', 'Pointer-to-Pen selection', 'fading after tool-switch collection', 'ghost hide/restore', 'compact popouts, screen edges, and no ready notifications',
                     'portal area PNG and cancellation', 'compositor action command', 'foreign caller isolation', 'lease cleanup after crash',
                     'automatic native selection and shortcut reclamation', 'safe companion disconnect'],
          'artifacts': str(session.directory)}
    (session.directory / 'result.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/debug/velx')
    parser.add_argument('--artifacts', type=Path)
    parser.add_argument('--two-monitors', action='store_true')
    parser.add_argument('--probe', type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.probe:
        probe(args.probe)
    else:
        directory = args.artifacts.resolve() if args.artifacts else Path(tempfile.mkdtemp(prefix='epic-wayland-'))
        directory.mkdir(parents=True, exist_ok=True)
        if any(directory.iterdir()):
            parser.error('--artifacts must name a new or empty directory')
        print(f'Artifacts: {directory}', flush=True)
        with Session(directory, args.binary.resolve(), args.two_monitors) as session:
            run(session)
