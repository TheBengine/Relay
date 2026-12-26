#!/usr/bin/env python3
"""Takes Relay's newer window out of the built interface: it has no layout for a
phone yet, and without it Relay shows the previous one, which has. And words
that name Windows, where the phone's sound is meant.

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
changed = 0
for file in root.glob("assets/*.js"):
    text = file.read_text(encoding="utf-8")
    if "Windows default" in text:
        file.write_text(text.replace("Windows default", "Phone default"), encoding="utf-8")
        changed += 1
if not changed:
    sys.exit("the interface no longer says \"Windows default\"; look at phone-web.py")
print("interface:", sum(file.stat().st_size for file in root.rglob("*") if file.is_file()) >> 20, "MB")
