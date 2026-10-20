#!/usr/bin/env python3
"""Extract .NET single-file bundle v6 using Microsoft's documented layout."""
import argparse
import io
import json
from pathlib import Path, PurePosixPath
import struct
import zlib

MAGIC = bytes.fromhex('8b1202b96a612038727b930214d7a03213f5b9e6efae3318ee3b2dce24b36aae')

def extract(source, output):
    data = source.read_bytes()
    marker = data.find(MAGIC)
    if marker < 8:
        raise ValueError('No .NET bundle marker')
    offset, = struct.unpack_from('<Q', data, marker - 8)
    stream = io.BytesIO(data)
    stream.seek(offset)
    def number(fmt):
        return struct.unpack(fmt, stream.read(struct.calcsize(fmt)))
    def string():
        size = 0
        for shift in range(0, 35, 7):
            byte = stream.read(1)[0]
            size |= (byte & 127) << shift
            if byte < 128:
                return stream.read(size).decode('utf-8')
        raise ValueError('Invalid string length')
    major, minor, count = number('<IIi')
    if major != 6 or not 0 <= count < 10000:
        raise ValueError(f'Unsupported bundle: {major}.{minor}, {count} files')
    bundle_id = string()
    number('<qqqqQ')
    entries = []
    for _ in range(count):
        start, size, compressed, kind = number('<qqqB')
        name = string()
        path = PurePosixPath(name.replace('\\', '/'))
        if path.is_absolute() or '..' in path.parts or ':' in name:
            raise ValueError(f'Unsafe bundle path: {name}')
        stored = compressed or size
        if min(start, size, stored) < 0 or start + stored > len(data):
            raise ValueError(f'Invalid bundle range: {name}')
        content = data[start:start + stored]
        if compressed:
            content = zlib.decompress(content, -15)
        if len(content) != size:
            raise ValueError(f'Incorrect extracted size: {name}')
        destination = output.joinpath(*path.parts)
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(content)
        entries.append(dict(name=name, size=size, kind=kind))
    output.joinpath('bundle-manifest.json').write_text(json.dumps(dict(version=f'{major}.{minor}', bundle_id=bundle_id, files=entries), indent=2))
    print(f'Extracted {count} files from .NET bundle {major}.{minor}')

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    extract(args.source, args.output)
