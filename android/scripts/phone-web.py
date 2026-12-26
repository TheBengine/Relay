#!/usr/bin/env python3
"""Takes Relay's newer window out of the built interface: it has no layout for a
phone yet, and without it Relay shows the previous one, which has. And words
that name Windows, where the phone's sound is meant.

    android/scripts/phone-web.py FOLDER

FOLDER is an unpacked web.zip and is changed.
"""
import base64
import hashlib
import pathlib
import shutil
import sys

root = pathlib.Path(sys.argv[1])
(root / "index-rust.html").unlink(missing_ok=True)
for folder in root.glob("assets/own-*"):
    shutil.rmtree(folder)


def fingerprint(data):
    return base64.b64encode(hashlib.sha384(data).digest())


# A page loads a script only with the fingerprint its caller has, so a changed
# script changes its callers too, up to the page itself.
parts = [*root.glob("assets/*.js"), *root.glob("*.html")]
held = {file: file.read_bytes() for file in parts}
new = {file: data.replace(b"Windows default", b"Phone default") for file, data in held.items()}
if new == held:
    sys.exit("the interface no longer says \"Windows default\"; look at phone-web.py")
known = {file: fingerprint(data) for file, data in held.items()}
moved = [file for file in parts if new[file] != held[file]]
for _ in range(20):
    if not moved:
        break
    swaps = [(known[file], fingerprint(new[file])) for file in moved]
    known |= {file: after for file, (_, after) in zip(moved, swaps)}
    before = dict(new)
    for old, after in swaps:
        new = {file: data.replace(old, after) for file, data in new.items()}
    moved = [file for file in parts if new[file] != before[file]]
else:
    sys.exit("the scripts of the interface name each other in a circle; look at phone-web.py")
for file, data in new.items():
    if data != held[file]:
        file.write_bytes(data)
print("interface:", sum(file.stat().st_size for file in root.rglob("*") if file.is_file()) >> 20, "MB")
