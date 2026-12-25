#!/usr/bin/env python3
"""Makes the built interface ready to ship: leaves out what Relay never uses, and packs the rest.

    python3 ui/pack.py trim <folder>
    python3 ui/pack.py archive <folder> <web.zip>

For scripts/build-web-ui.sh. Every member fetches these files with every update, so size matters.
"""
import json
import os
import pathlib
import re
import sys
import zipfile

# Fluxer's own Chinese, Japanese and Korean fonts are 90 MB. Every Windows 10 and 11 has fonts for these scripts,
# and the page's list of fonts goes on to them.
OWN_FONTS = ("Fluxer Sans SC", "Fluxer Sans TC", "Fluxer Sans JP", "Fluxer Sans KR")
# Sound and camera effects of a browser: Relay's microphone and camera run in Rust, and the page may not open either.
# Module of Fluxer's client -> what it is.
BROWSER_ONLY = {
    "npm/onnxruntime-web/dist/ort-wasm-simd-threaded.asyncify.wasm": "camera effects",
    "fluxer_app/src/features/voice/utils/noise_suppression/deepfilternet3/DeepFilterNet3_onnx.tar.gz": "noise removal",
    "fluxer_app/src/features/voice/utils/noise_suppression/deepfilternet3/df_bg.wasm": "noise removal",
}
FACE = re.compile(r"@font-face\s*\{.*?\}", re.S)
FAMILY = re.compile(r"font-family:\s*[\"']?([^;}\"']+)")
FILE = re.compile(r"[0-9a-f]{16}\.woff2")


def used(folder: pathlib.Path, wanted: str) -> pathlib.Path:
    """The file that a module of Fluxer's client stands for, whose name is made from its content."""
    modules = json.loads((folder / "module-map.json").read_text(encoding="utf-8"))["modules"]
    if wanted not in modules:
        sys.exit(f"Fluxer's client has no {wanted} any more: look at ui/pack.py")
    module = modules[wanted]
    for chunk in module["files"]:
        text = (folder / chunk).read_text(encoding="utf-8")
        found = re.search(rf'\b{module["id"]}\(\w,\w,(\w)\)\{{\w\.exports=\1\.p\+"(assets/[^"]+)"', text)
        if found:
            return folder / found[2]
    sys.exit(f"the file of {wanted} was not found: look at ui/pack.py")


def trim(folder: pathlib.Path) -> None:
    gone = {used(folder, module) for module in BROWSER_ONLY}
    kept, families = set(), set()
    for sheet in sorted((folder / "assets").rglob("*.css")):
        text = sheet.read_text(encoding="utf-8")

        def keep(face: re.Match) -> str:
            family = FAMILY.search(face[0])
            files = {folder / "assets" / name for name in FILE.findall(face[0])}
            if family and family[1].strip() in OWN_FONTS:
                families.add(family[1].strip())
                gone.update(files)
                return ""
            kept.update(files)
            return face[0]

        shorter = FACE.sub(keep, text)
        if shorter != text:
            # The page still asks for the sheet by its name.
            sheet.write_text(shorter.strip() + "\n", encoding="utf-8")
    if families != set(OWN_FONTS):
        sys.exit(f"fonts not found: {sorted(set(OWN_FONTS) - families)}. Look at ui/pack.py")
    gone -= kept
    saved = 0
    for file in sorted(gone):
        if file.exists():
            saved += file.stat().st_size
            file.unlink()
    print(f"left out {len(gone)} files that Relay does not use, {saved / 1e6:.0f} MB")


# Packed already.
PACKED = (".woff2", ".png", ".webp", ".avif", ".mp3", ".ogg", ".gz", ".jpg")
# Left as they are for the installer: it packs all of them together, and the hundred grammars for coloured code are so
# alike that they become a quarter of what they are when each is packed by itself. Relay also opens them sooner.
TOGETHER = (".wasm",)


def archive(folder: pathlib.Path, target: pathlib.Path) -> None:
    """Fixed order and dates, so the same input gives the same file."""
    names = sorted(
        os.path.relpath(os.path.join(base, name), folder).replace(os.sep, "/")
        for base, _, files in os.walk(folder)
        for name in files
    )
    # The alike ones next to each other.
    names.sort(key=lambda name: name.endswith(TOGETHER))
    with zipfile.ZipFile(target, "w") as out:
        for name in names:
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.external_attr = 0o644 << 16
            info.compress_type = zipfile.ZIP_STORED if name.endswith(PACKED + TOGETHER) else zipfile.ZIP_DEFLATED
            out.writestr(info, (folder / name).read_bytes(), compresslevel=9)
    print(f"{len(names)} files packed into {target}")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["trim", folder]:
            trim(pathlib.Path(folder))
        case ["archive", folder, target]:
            archive(pathlib.Path(folder), pathlib.Path(target))
        case _:
            sys.exit(__doc__)
