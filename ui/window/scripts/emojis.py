#!/usr/bin/env python3
"""Writes crates/base/src/unicode_emojis/table.txt from the source's emojis.json.

  #category
  names (comma)<TAB>display name<TAB>emoji<TAB>keywords (comma)     one emoji
  >names<TAB>display name, or ": rest" after its emoji's<TAB>emoji  a skin of the emoji above
  !shortcut<TAB>name
"""
import json, os, pathlib
here = pathlib.Path(__file__).resolve().parent.parent
home = pathlib.Path(os.environ.get("RW_HOME", "/tmp/rw/kit"))
data = json.loads((home / "src/fluxer_app/src/media/data/emojis.json").read_text())
out = []
for category, emojis in data["categories"].items():
    out.append(f"#{category}")
    for e in emojis:
        out.append("\t".join([",".join(e["names"]), e["displayName"], e["surrogates"], ",".join(e.get("keywords", []))]))
        for s in e.get("skins", []):
            shown = s["displayName"]
            if shown.startswith(e["displayName"] + ": "):
                shown = shown[len(e["displayName"]):]
            out.append(">" + "\t".join([",".join(s["names"]), shown, s["surrogates"]]))
out += [f"!{shortcut}\t{name}" for shortcut, name in data["shortcuts"].items()]
(here / "crates/base/src/unicode_emojis/table.txt").write_text("\n".join(out) + "\n")
