#!/usr/bin/env python3
"""Measure retained anonymous memory in an isolated native Wayland session."""
import argparse
import importlib.util
import json
from pathlib import Path
import statistics
import shutil
import tempfile
import time

spec = importlib.util.spec_from_file_location('native_wayland', Path(__file__).with_name('test-native-wayland.py'))
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


def memory(pid):
    fields = {}
    for line in Path(f'/proc/{pid}/smaps_rollup').read_text().splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1].isdigit():
            fields[parts[0].rstrip(':')] = int(parts[1])
    return {'rss_kib': fields['Rss'], 'anonymous_kib': fields['Anonymous'],
            'private_kib': fields['Private_Clean'] + fields['Private_Dirty']}


def sample(session, app, phase, start):
    shell = next(p for p in session.processes if Path(f'/proc/{p.pid}/comm').read_text().strip() == 'gnome-shell')
    row = {'seconds': round(time.monotonic()-start, 2), 'phase': phase,
           'app': memory(app.pid), 'shell': memory(shell.pid)}
    with (session.directory / 'samples.jsonl').open('a') as stream:
        stream.write(json.dumps(row) + '\n')
    print(json.dumps(row), flush=True)
    return row


def run(args, directory):
    rows = []
    extension_source = args.extension_source
    if args.collect or args.heap:
        extension_source = directory / 'probe-extension'
        shutil.copytree(args.extension_source or native.ROOT / 'gnome-extension/epic-pen-rust@local', extension_source)
        source = extension_source / 'extension.js'
        js = source.read_text().replace("import Gio from 'gi://Gio';", "import Gio from 'gi://Gio';\nimport * as System from 'system';")
        js = js.replace('<method name="Status">', '<method name="Collect"/><method name="Dump"><arg type="s" direction="in"/></method><method name="Status">')
        js = js.replace('    StatusAsync(', '    CollectAsync(_params, invocation) { System.gc(); invocation.return_value(null); }\n    DumpAsync([path], invocation) { System.gc(); System.dumpHeap(path); invocation.return_value(null); }\n\n    StatusAsync(')
        source.write_text(js)
    with native.Session(directory, args.binary.resolve(), with_input=args.mode not in ['idle', 'restart'], extension_source=extension_source) as session:
        app = session.start([str(args.binary.resolve()), '--backend=wayland'], 'app')
        native.wait_for(lambda: len(session.status()['windows']) == 2, 'App did not create native windows')
        if not args.overview:
            session.call('org.gnome.Shell', '/org/gnome/Shell', 'org.freedesktop.DBus.Properties',
                'Set', '(ssv)', ('org.gnome.Shell', 'OverviewActive', native.GLib.Variant('b', False)))
        start = time.monotonic()
        while time.monotonic() - start < args.warmup:
            time.sleep(.25)
        if args.heap:
            session.shell('Dump', '(s)', (str(directory / 'before.heap'),))
        start = time.monotonic()
        next_sample = 0
        cycles = 0
        while (cycles < args.cycles if args.cycles else time.monotonic() - start < args.seconds):
            if time.monotonic() - start >= next_sample:
                if args.collect:
                    session.shell('Collect')
                rows.append(sample(session, app, args.mode, start))
                next_sample += 1
            if args.mode == 'idle':
                time.sleep(.05)
            elif args.mode == 'draw':
                session.shortcut(4)
                session.drag(700, 400, 900, 500)
                session.shortcut(8)
            elif args.mode == 'panels':
                toolbar = next(w for w in session.status()['windows'] if w['title'] == 'Velx')
                session.screenshot(f'panel-cycle-{cycles}') if cycles == 0 else None
                session.click(toolbar['x']+25, toolbar['y']+155)
                if not any(' Panel ' in w['title'] for w in session.status()['windows']):
                    session.click(toolbar['x']+25, toolbar['y']+155)
                panel = native.wait_for(lambda: next((w for w in session.status()['windows'] if ' Panel ' in w['title']), None), 'Flyout did not open')
                session.click(panel['x']+23, panel['y']+38)
                native.wait_for(lambda: not any(' Panel ' in w['title'] for w in session.status()['windows']), 'Flyout did not close')
            elif args.mode == 'capture':
                session.shortcut(99)
                session.drag(700, 400, 1000, 600)
            elif args.mode == 'restart':
                app.terminate()
                app.wait(timeout=5)
                native.wait_for(lambda: not session.status()['connected'], 'Lease was not released')
                app = session.start([str(args.binary.resolve()), '--backend=wayland'], 'app')
                native.wait_for(lambda: len(session.status()['windows']) == 2, 'Restarted app did not map')
                time.sleep(.1)
            cycles += 1
        if args.collect:
            session.shell('Collect')
        rows.append(sample(session, app, args.mode, start))
        if args.heap:
            session.shell('Dump', '(s)', (str(directory / 'after.heap'),))
    count = max(1, len(rows)//4)
    growth = {process: round((statistics.median(r[process]['anonymous_kib'] for r in rows[-count:]) -
                            statistics.median(r[process]['anonymous_kib'] for r in rows[:count]))/1024, 2)
              for process in ['app', 'shell']}
    report = {'mode': args.mode, 'cycles': cycles, 'collected': args.collect, 'anonymous_growth_mib': growth, 'samples': rows, 'budget_mib': args.budget_mib}
    (directory / 'memory.json').write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps({'growth_mib': growth, 'artifacts': str(directory)}), flush=True)
    assert all(v <= args.budget_mib for v in growth.values()), f'Sustained anonymous-memory growth: {growth}'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mode', choices=['idle', 'draw', 'capture', 'restart', 'panels'], default='idle')
    parser.add_argument('--overview', action='store_true', help='Keep GNOME startup overview open during the measurement')
    parser.add_argument('--heap', action='store_true')
    parser.add_argument('--collect', action='store_true', help='Force GC only in an instrumented private companion copy')
    parser.add_argument('--extension-source', type=Path)
    parser.add_argument('--cycles', type=int)
    parser.add_argument('--binary', type=Path, default=native.ROOT / 'dist/velx-linux-x86_64')
    parser.add_argument('--seconds', type=float, default=40)
    parser.add_argument('--warmup', type=float, default=10)
    parser.add_argument('--budget-mib', type=float, default=16)
    args = parser.parse_args()
    directory = Path(tempfile.mkdtemp(prefix='epic-memory-'))
    print(f'Artifacts: {directory}', flush=True)
    run(args, directory)
