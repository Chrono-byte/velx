"""Merge pinned upstream subsets into a native font; requires fonttools[woff]==4.61.1."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from fontTools import version
from fontTools.merge import Merger
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.ttLib import TTFont

root = Path(sys.argv[1]).resolve()
revision = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
assert revision == "b7de45e88111f5680ae4bb3c3f3541c7d3b279fe"
assert version == "4.61.1"
source = root / "packages/excalidraw/fonts/Excalifont"
output = Path(__file__).resolve().parents[1] / "assets/fonts"
output.mkdir(parents=True, exist_ok=True)
references = {}
sources = []
modified = 0
created = None
with tempfile.TemporaryDirectory() as directory:
    native = []
    for path in sorted(source.glob("*.woff2")):
        font = TTFont(path)
        modified = max(modified, font["head"].modified)
        created = font["head"].created if created is None else min(created, font["head"].created)
        glyphs = font.getGlyphSet()
        for codepoint, name in font.getBestCmap().items():
            pen = DecomposingRecordingPen(glyphs)
            glyphs[name].draw(pen)
            reference = (font["hmtx"][name], pen.value)
            assert codepoint not in references or references[codepoint] == reference
            references[codepoint] = reference
        sources.append({"file": path.name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()})
        font.flavor = None
        font.recalcTimestamp = False
        font.recalcBBoxes = False
        target = Path(directory) / f"{len(native)}.ttf"
        font.save(target)
        native.append(str(target))
    font = Merger().merge(native)
    font.recalcTimestamp = False
    font.recalcBBoxes = False
    font["head"].modified = modified
    font["head"].created = created
    target = output / "Excalifont-Regular.ttf"
    font.save(target)

font = TTFont(target)
assert set(font.getBestCmap()) == set(references)
glyphs = font.getGlyphSet()
for codepoint, name in font.getBestCmap().items():
    pen = DecomposingRecordingPen(glyphs)
    glyphs[name].draw(pen)
    assert (font["hmtx"][name], pen.value) == references[codepoint], hex(codepoint)
metadata = {"revision": revision, "fonttools": version, "sources": sources,
            "sha256": hashlib.sha256(target.read_bytes()).hexdigest(),
            "codepoints": sorted(references), "units_per_em": font["head"].unitsPerEm,
            "advances": [[codepoint, references[codepoint][0][0]] for codepoint in sorted(references)]}
(output / "Excalifont-provenance.json").write_text(json.dumps(metadata, indent=2) + "\n")
index = (source / "index.ts").read_text()
license_text = "Copyright (c) 2024 by Excalidraw. All rights reserved.\n\n" + index[index.index("SIL OPEN FONT LICENSE Version"):index.index(" */")].strip() + "\n"
(output / "Excalifont-OFL.txt").write_text(license_text)
print(f"Verified native Excalifont: {len(references)} codepoints, identical advances and outlines")
