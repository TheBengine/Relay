#!/usr/bin/env python3
"""How far the pictures of two runs of try-window.py are from each other. Needs Pillow.

    python3 scripts/try-compare.py shots shots/present
"""
import pathlib
import sys

from PIL import Image, ImageChops

ours, present = map(pathlib.Path, sys.argv[1:3])
for path in sorted(ours.glob("*.png"), key=lambda path: int(path.name.split("-")[0])):
    other = present / path.name
    if not other.exists():
        print(f"{path.stem}: no such picture of the present window")
        continue
    a, b = (Image.open(file).convert("RGB") for file in (path, other))
    if a.size != b.size:
        print(f"{path.stem}: {a.size} and {b.size}")
        continue
    off = ImageChops.difference(a, b).convert("L").point(lambda value: 255 if value > 8 else 0)
    off.save(ours / f"{path.stem}-differs.jpg")
    # Where: the parts of a 4 by 3 grid that hold most of it.
    wide, high = a.width / 4, a.height / 3
    parts = {f"{'top middle bottom'.split()[y]} {x + 1}/4": off.crop((int(x * wide), int(y * high), int((x + 1) * wide), int((y + 1) * high))).histogram()[255]
             for y in range(3) for x in range(4)}
    most = [name for name, count in sorted(parts.items(), key=lambda part: -part[1])[:3] if count]
    share = off.histogram()[255] / (a.width * a.height)
    print(f"{path.stem}: {share:.2%} of {a.width}x{a.height} differs {off.getbbox() or ''} {', '.join(most)}")
