#!/usr/bin/env bun
/** Run native X11 checks on a private Xvfb display with Openbox and xcompmgr. */
import { spawn, spawnSync } from "node:child_process";
import { mkdtemp, open } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
for (const program of ["Xvfb", "openbox", "xcompmgr"]) {
  if (spawnSync("which", [program], { stdio: "ignore" }).status !== 0) throw new Error(`${program} is required for the isolated X11 check`);
}
const directory = await mkdtemp(join(tmpdir(), "epic-xvfb-"));
console.log(`Artifacts: ${directory}`);
const children: ReturnType<typeof spawn>[] = [];
const logs: Awaited<ReturnType<typeof open>>[] = [];
function start(command: string, args: string[], env: NodeJS.ProcessEnv, logName: string) {
  const log = open(join(directory, logName), "w");
  return log.then(handle => {
    logs.push(handle);
    const child = spawn(command, args, { cwd: ROOT, env, stdio: ["ignore", "pipe", "pipe"], detached: true });
    children.push(child);
    const stream = handle.createWriteStream({ autoClose: false });
    child.stdout?.pipe(stream);
    child.stderr?.pipe(stream);
    return child;
  });
}
function delay(ms: number) { return new Promise(resolve => setTimeout(resolve, ms)); }
async function stop() {
  for (const child of [...children].reverse()) {
    if (child.exitCode !== null || child.signalCode !== null) continue;
    try { process.kill(-child.pid!, "SIGTERM"); } catch { continue; }
    await Promise.race([new Promise<void>(resolve => child.once("exit", () => resolve())), delay(5000)]);
    if (child.exitCode === null && child.signalCode === null) { try { process.kill(-child.pid!, "SIGKILL"); } catch {} }
  }
  await Promise.all(logs.map(log => log.close()));
}
try {
  const xvfb = await start("Xvfb", ["-displayfd", "1", "-screen", "0", "1280x800x24", "-nolisten", "tcp"], process.env, "xvfb.log");
  const display = await new Promise<string>((resolve, reject) => {
    const timeout = setTimeout(() => reject(new Error(`Xvfb startup timed out; see ${directory}`)), 10000);
    xvfb.stdout!.once("data", data => { clearTimeout(timeout); resolve(String(data).trim()); });
    xvfb.once("exit", code => { clearTimeout(timeout); reject(new Error(`Xvfb exited (${code}); see ${directory}/xvfb.log`)); });
  });
  if (!/^\d+$/.test(display)) throw new Error(`Xvfb failed: ${join(directory, "xvfb.log")}`);
  const env = { ...process.env, DISPLAY: `:${display}`, XDG_SESSION_TYPE: "x11", XDG_DATA_HOME: join(directory, "data"), XDG_CONFIG_HOME: join(directory, "config"), EPIC_PEN_ARTIFACT_DIR: directory };
  delete env.WAYLAND_DISPLAY;
  delete env.XAUTHORITY;
  await start("openbox", ["--sm-disable"], env, "openbox.log");
  await start("xcompmgr", ["-n"], env, "compositor.log");
  await delay(1000);
  if (children.some(child => child.exitCode !== null)) throw new Error(`Private X11 session failed; see ${directory}`);
  const test = spawnSync("cargo", ["test", "--test", "native_x11", "--locked", "--", "--ignored", "--nocapture"], { cwd: ROOT, env, stdio: "inherit" });
  if (test.status !== 0) process.exitCode = test.status ?? 1;
} finally {
  await stop();
}
