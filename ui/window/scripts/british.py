#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Texts in the crates that the window says in British English, but that stand there as in the source.

    python3 scripts/british.py [crates/area-settings ...]

The present window runs in en-GB, whose catalogue changes about 380 texts ("Colors" and "..." among them).
"""
import json, os, pathlib, re, sys

home = pathlib.Path(os.environ.get("RW_HOME", "/tmp/rw/kit"))
catalogue = (home / "src/fluxer_app/src/features/i18n/locales/en-GB/messages.po").read_text()
said = {}
for one in re.finditer(r'^msgid ((?:".*"\n)+)msgstr ((?:".*"\n)+)', catalogue, re.M):
    text, british = ("".join(map(json.loads, part.split("\n")[:-1])) for part in one.groups())
    if text and british and text != british:
        said[text] = british
found = 0
for root in sys.argv[1:] or ["crates"]:
    for file in sorted(pathlib.Path(root).rglob("*.rs")):
        for at, line in enumerate(file.read_text().split("\n"), 1):
            for text in re.findall(r'(?<![\w\\])"((?:[^"\\]|\\.)+)"', line):
                text = text.replace('\\"', '"')
                if text in said and " " in text + (" " if text[:1].isupper() else ""):
                    found += 1
                    print(f"{file}:{at}: {text!r} -> {said[text]!r}")
print(f"{found} texts")
