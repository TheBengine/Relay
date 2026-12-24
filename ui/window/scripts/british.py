#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""scripts/british.py [--check]: the window speaks British English, the source's texts are American.
Puts the texts of locales/en-GB in place of the source's wherever a Rust text is one of them:
in `tr!`, and elsewhere when it is more than one word."""
import ast, os, re, sys
from pathlib import Path

here = Path(__file__).resolve().parent.parent
kit = os.environ.get("RW_HOME", "/tmp/rw/kit")
po = Path(kit, "src/fluxer_app/src/features/i18n/locales/en-GB/messages.po").read_text()
read = lambda lines: "".join(ast.literal_eval(line) for line in lines.splitlines())
said = {read(a): read(b) for a, b in re.findall(r'^msgid ((?:".*"\n)+)msgstr ((?:".*"\n?)+)', po, re.M)}
said = {a: b for a, b in said.items() if b and a != b}
# Two texts there have a renamed place for a value, which would stay empty.
places = lambda text: sorted(re.findall(r"\{(\w+)", text))
said = {a: b for a, b in said.items() if places(a) == places(b)}
found = 0
for file in sorted(here.glob("crates/*/src/**/*.rs")):
    if file.parts[len(here.parts) + 1] in ("css", "gallery"):
        continue
    text = file.read_text()

    # "Color picker" outside of `tr!` is react-aria's own.
    def british(match):
        global found
        us = match[2].replace('\\"', '"')
        if us not in said or (us == "Color picker" and not match[1]) or not (match[1] or " " in us or file.name == "texts.rs"):
            return match[0]
        found += 1
        print(f"{file.relative_to(here)}: {us}")
        return (match[1] or "") + '"' + said[us].replace('"', '\\"') + '"'

    new = re.sub(r'(tr!\(\s*)?"((?:[^"\\\n]|\\.)*)"', british, text)
    if new != text and "--check" not in sys.argv:
        file.write_text(new)
print(found, "texts")
