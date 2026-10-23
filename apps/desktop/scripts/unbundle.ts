#!/usr/bin/env bun
/** Extract .NET single-file bundle v6 using Microsoft's documented layout. */
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { inflateRawSync } from "node:zlib";

const MAGIC = Buffer.from("8b1202b96a612038727b930214d7a03213f5b9e6efae3318ee3b2dce24b36aae", "hex");

class Reader {
  offset = 0;
  constructor(readonly data: Buffer, offset: number) { this.offset = offset; }
  number(kind: "bigint64"): bigint;
  number(kind: "uint32" | "int32" | "uint8"): number;
  number(kind: "bigint64" | "uint32" | "int32" | "uint8"): bigint | number {
    const value = kind === "bigint64" ? this.data.readBigInt64LE(this.offset) : kind === "uint32" ? this.data.readUInt32LE(this.offset) : kind === "int32" ? this.data.readInt32LE(this.offset) : this.data.readUInt8(this.offset);
    this.offset += kind === "bigint64" ? 8 : kind === "uint8" ? 1 : 4;
    return value;
  }
  string() {
    let size = 0;
    for (let shift = 0; shift < 35; shift += 7) {
      const byte = this.number("uint8");
      size |= (byte & 127) << shift;
      if (byte < 128) {
        const value = this.data.subarray(this.offset, this.offset + size).toString("utf8");
        this.offset += size;
        return value;
      }
    }
    throw new Error("Invalid string length");
  }
}

async function extract(source: string, output: string) {
  const data = await readFile(source);
  const marker = data.indexOf(MAGIC);
  if (marker < 8) throw new Error("No .NET bundle marker");
  const offset = Number(data.readBigUInt64LE(marker - 8));
  const stream = new Reader(data, offset);
  const major = stream.number("uint32");
  const minor = stream.number("uint32");
  const count = stream.number("int32");
  if (major !== 6 || count < 0 || count >= 10000) throw new Error(`Unsupported bundle: ${major}.${minor}, ${count} files`);
  const bundleId = stream.string();
  stream.offset += 32;
  const entries = [];
  for (let i = 0; i < count; i++) {
    const start = Number(stream.number("bigint64"));
    const size = Number(stream.number("bigint64"));
    const compressed = Number(stream.number("bigint64"));
    const kind = stream.number("uint8");
    const name = stream.string();
    const normalized = name.replaceAll("\\", "/");
    if (normalized.startsWith("/") || normalized.split("/").includes("..") || name.includes(":")) throw new Error(`Unsafe bundle path: ${name}`);
    const stored = compressed || size;
    if (Math.min(start, size, stored) < 0 || start + stored > data.length) throw new Error(`Invalid bundle range: ${name}`);
    const packed = data.subarray(start, start + stored);
    const content = compressed ? inflateRawSync(packed) : packed;
    if (content.length !== size) throw new Error(`Incorrect extracted size: ${name}`);
    const destination = join(output, ...normalized.split("/"));
    await mkdir(dirname(destination), { recursive: true });
    await writeFile(destination, content);
    entries.push({ name, size, kind });
  }
  await writeFile(join(output, "bundle-manifest.json"), `${JSON.stringify({ version: `${major}.${minor}`, bundle_id: bundleId, files: entries }, null, 2)}\n`);
  console.log(`Extracted ${count} files from .NET bundle ${major}.${minor}`);
}

const [source, output] = process.argv.slice(2);
if (!source || !output) throw new Error("Usage: bun scripts/unbundle.ts <source> <output>");
await extract(resolve(source), resolve(output));
