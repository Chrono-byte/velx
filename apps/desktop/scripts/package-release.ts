#!/usr/bin/env bun
/** Package an existing optimized binary; never invokes Cargo. */
import { createHash } from "node:crypto";
import { access, copyFile, mkdir, mkdtemp, readdir, readFile, rm, writeFile, chmod } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const TARGETS = {
  "linux-x86_64": ["x86_64-unknown-linux-gnu", "velx"],
  "windows-x86_64": ["x86_64-pc-windows-msvc", "velx.exe"],
} as const;
const version = (await readFile(join(ROOT, "Cargo.toml"), "utf8")).match(/^version\s*=\s*"([^"]+)"/m)?.[1];
if (!version) throw new Error("Could not read package version from Cargo.toml");

const args = process.argv.slice(2);
if (args.includes("--check-version")) {
  const tag = process.env.RELEASE_TAG;
  if (tag !== `v${version}`) throw new Error(`Release tag ${JSON.stringify(tag)} must match Cargo.toml: v${version}`);
  process.exit(0);
}
const platform = args[0] as keyof typeof TARGETS;
if (!(platform in TARGETS)) throw new Error(`Platform is required: ${Object.keys(TARGETS).join(", ")}`);
const [target, executable] = TARGETS[platform];
const binary = join(ROOT, "target", target, "release", executable);
try { await access(binary); } catch { throw new Error(`Missing release binary: ${binary}`); }
const output = join(ROOT, "dist", "release");
await mkdir(output, { recursive: true });
const name = `velx-${version}-${platform}`;
const temp = await mkdtemp(join(tmpdir(), "velx-release-"));
const bundle = join(temp, name);
const assets: string[] = [];

async function copyTree(source: string, destination: string) {
  await mkdir(destination, { recursive: true });
  for (const entry of await readdir(source, { withFileTypes: true })) {
    const from = join(source, entry.name), to = join(destination, entry.name);
    if (entry.isDirectory()) await copyTree(from, to);
    else await copyFile(from, to);
  }
}
function run(command: string, argv: string[], cwd = ROOT) {
  const result = spawnSync(command, argv, { stdio: "inherit", cwd });
  if (result.status !== 0) throw new Error(`${command} failed (${result.status ?? result.signal})`);
}
function zipWindows(sourceDir: string, archive: string) {
  const command = `Compress-Archive -Path '${sourceDir.replaceAll("'", "''")}' -DestinationPath '${archive.replaceAll("'", "''")}' -Force`;
  const result = spawnSync("powershell", ["-NoProfile", "-NonInteractive", "-Command", command], { stdio: "inherit" });
  if (result.status !== 0) throw new Error(`Compress-Archive failed (${result.status ?? result.signal})`);
}
try {
  await mkdir(bundle);
  await copyFile(binary, join(bundle, executable));
  for (const file of ["README.md", "THIRD_PARTY_NOTICES.md"]) await copyFile(join(ROOT, file), join(bundle, file));
  await mkdir(join(bundle, "docs"));
  await copyFile(join(ROOT, "docs", "guide.md"), join(bundle, "docs", "guide.md"));
  await mkdir(join(bundle, "assets", "fonts"), { recursive: true });
  for (const file of ["Excalifont-OFL.txt", "Excalifont-provenance.json"]) await copyFile(join(ROOT, "assets", "fonts", file), join(bundle, "assets", "fonts", file));
  if (platform === "linux-x86_64") {
    await chmod(join(bundle, executable), 0o755);
    await copyTree(join(ROOT, "data"), join(bundle, "data"));
    const archive = join(output, `${name}.tar.gz`);
    run("tar", ["-czf", archive, "-C", temp, name]);
    const extensionZip = join(output, "epic-pen-rust@local.shell-extension.zip");
    const zipped = spawnSync("zip", ["-qr", extensionZip, "."], { cwd: join(ROOT, "gnome-extension", "epic-pen-rust@local"), stdio: "inherit" });
    if (zipped.status !== 0) throw new Error("zip failed for shell extension");
    assets.push(extensionZip, archive);
  } else {
    const archive = join(output, `${name}.zip`);
    if (process.platform === "win32") zipWindows(bundle, archive);
    else run("zip", ["-qr", archive, name], temp);
    assets.push(archive);
  }
  const sums = await Promise.all(assets.sort().map(async path => `${createHash("sha256").update(await readFile(path)).digest("hex")}  ${basename(path)}`));
  await writeFile(join(output, `SHA256SUMS-${platform}`), `${sums.join("\n")}\n`);
  console.log(`Packaged ${platform} into ${output}`);
} finally {
  await rm(temp, { recursive: true, force: true });
}
