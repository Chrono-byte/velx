#!/usr/bin/env python3
"""Run native X11 checks on a private Xvfb display with Openbox and xcompmgr."""
import os
from pathlib import Path
import shutil
import select
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parent.parent
for program in ['Xvfb', 'openbox', 'xcompmgr']:
    if not shutil.which(program):
        raise SystemExit(f'{program} is required for the isolated X11 check')
directory = Path(tempfile.mkdtemp(prefix='epic-xvfb-'))
print(f'Artifacts: {directory}', flush=True)
processes = []
logs = []
try:
    log = (directory / 'xvfb.log').open('w')
    logs.append(log)
    server = subprocess.Popen(['Xvfb', '-displayfd', '1', '-screen', '0', '1280x800x24', '-nolisten', 'tcp'], stdout=subprocess.PIPE, stderr=log, text=True)
    processes.append(server)
    if not select.select([server.stdout], [], [], 10)[0]:
        raise RuntimeError(f'Xvfb startup timed out; see {directory}')
    display = server.stdout.readline().strip()
    if not display.isdigit():
        raise RuntimeError(f'Xvfb failed: {directory / "xvfb.log"}')
    env = os.environ | {'DISPLAY': f':{display}', 'XDG_SESSION_TYPE': 'x11',
                        'XDG_DATA_HOME': str(directory / 'data'),
                        'XDG_CONFIG_HOME': str(directory / 'config'),
                        'EPIC_PEN_ARTIFACT_DIR': str(directory)}
    env.pop('WAYLAND_DISPLAY', None)
    env.pop('XAUTHORITY', None)
    for name, command in [('openbox', ['openbox', '--sm-disable']), ('compositor', ['xcompmgr', '-n'])]:
        log = (directory / f'{name}.log').open('w')
        logs.append(log)
        processes.append(subprocess.Popen(command, env=env, stdout=log, stderr=subprocess.STDOUT))
    time.sleep(1)
    if any(p.poll() is not None for p in processes):
        raise RuntimeError(f'Private X11 session failed; see {directory}')
    result = subprocess.run(['cargo', 'test', '--test', 'native_x11', '--locked', '--', '--ignored', '--nocapture'], cwd=ROOT, env=env)
    raise SystemExit(result.returncode)
finally:
    for process in reversed(processes):
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
    for log in logs:
        log.close()
