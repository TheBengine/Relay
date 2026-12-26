#!/usr/bin/env python3
"""Takes Relay's newer window out of the built interface: it has no layout for a
phone yet, and without it Relay shows the previous one, which has.

    android/scripts/phone-web.py FOLDER

FOLDER is an unpacked web.zip and is changed.
"""
import pathlib
import shutil
import sys

root = pathlib.Path(sys.argv[1])
(root / "index-rust.html").unlink(missing_ok=True)
for folder in root.glob("assets/own-*"):
    shutil.rmtree(folder)
print("interface:", sum(file.stat().st_size for file in root.rglob("*") if file.is_file()) >> 20, "MB")
