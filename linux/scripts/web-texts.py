#!/usr/bin/env python3
"""Copy Relay's window (web.zip) with the sentences that name Windows changed.

Both words are seven letters long, so the text also fits inside the compiled
program of the window. Usage: web-texts.py web.zip new-web.zip
"""
import sys
import zipfile

TEXTS = [
    b"Windows default",
    b"Windows sound settings",
    b"supported Windows audio period",
    b"Text on Windows now uses",
    b"Windows app",
    b"instead of the Windows system font",
    b"Use Relay Sans on Windows",
]
CHANGES = [(text, text.replace(b"Windows", b"Desktop")) for text in TEXTS]


def main(source: str, result: str) -> None:
    seen = set()
    with zipfile.ZipFile(source) as old, zipfile.ZipFile(result, "w") as new:
        for item in old.infolist():
            data = old.read(item)
            if item.filename.endswith((".js", ".wasm")):
                for text, changed in CHANGES:
                    if text in data:
                        seen.add(text)
                        data = data.replace(text, changed)
            new.writestr(item, data, compress_type=item.compress_type)
    # A sentence that is gone was reworded: look at it again.
    missing = [text.decode() for text in TEXTS if text not in seen]
    if missing:
        sys.exit(f"not found in {source}: {missing}")


if __name__ == "__main__":
    main(*sys.argv[1:])
