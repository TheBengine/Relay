#!/usr/bin/env python3
"""Makes CI's saved Rust builds hold what seldom changes, and be used again.

    python3 scripts/ci-build-cache.py settle              before the build
    python3 scripts/ci-build-cache.py trim target ...     before saving

The usual Rust cache throws away everything built from this repository, and
that includes the changed libraries in vendor/ (WebRTC's C++ binding alone is
minutes on Windows). They are kept here instead, and Relay's own crates, which
nearly every change touches, are left out.

settle: Cargo decides by a file's time whether something must be built again,
and a fresh checkout gives every file the time "now". The files in vendor/ get
one fixed old time. That is right only because the saved build is found by a
key made from the contents of those files (see .github/actions/rust-build).

trim: removes what the next run cannot use, so that saving and fetching stay
short.
"""
from __future__ import annotations
import json
import os
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
VENDORED = ('vendor', 'iroh-helper/vendor')
# 1 January 2020. Older than any build, newer than what zip files can hold.
SETTLED = 1577836800


def settle(root: pathlib.Path = ROOT) -> int:
    count = 0
    for name in VENDORED:
        # Folders too: a build script may ask Cargo to watch a whole folder.
        for folder, _, files in os.walk(root / name, topdown=False):
            for file in files:
                os.utime(os.path.join(folder, file), (SETTLED, SETTLED))
                count += 1
            os.utime(folder, (SETTLED, SETTLED))
    return count


def own_names(manifest: pathlib.Path) -> set[str]:
    """What Cargo calls the files built from this workspace's own crates."""
    listed = json.loads(subprocess.run(
        ['cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1', '--manifest-path', str(manifest)],
        check=True, capture_output=True, text=True, encoding='utf-8').stdout)
    names = set()
    for package in listed['packages']:
        names.add(package['name'])
        names.update(target['name'] for target in package['targets'])
    names.discard('build-script-build')
    return names | {name.replace('-', '_') for name in names}


def built_from(file: str, names: set[str]) -> bool:
    """relay_server-0a1b2c3d4e5f6071.d, librelay_server-….rlib, relay-server-…"""
    stem = file.split('.')[0]
    name, dash, digest = stem.rpartition('-')
    if not dash or len(digest) != 16 or not all(letter in '0123456789abcdef' for letter in digest):
        return False
    return name in names or name.removeprefix('lib') in names


def remove(path: pathlib.Path) -> None:
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink()


def trim(target: pathlib.Path, names: set[str]) -> None:
    for profile in [folder.parent for folder in target.glob('**/.fingerprint') if folder.is_dir()]:
        for entry in list(profile.iterdir()):
            if entry.name not in ('build', 'deps', '.fingerprint'):
                remove(entry)
        for kind in ('build', 'deps', '.fingerprint'):
            for entry in list((profile / kind).iterdir()) if (profile / kind).is_dir() else ():
                if built_from(entry.name, names):
                    remove(entry)


def size(folder: pathlib.Path) -> int:
    return sum(file.stat().st_size for file in folder.rglob('*') if file.is_file())


def trim_registry() -> None:
    """Cargo unpacks its downloads again by itself, except where a C library's
    build watches the unpacked files."""
    home = pathlib.Path(os.environ.get('CARGO_HOME') or pathlib.Path.home() / '.cargo')
    for package in (home / 'registry' / 'src').glob('*/*'):
        if '-sys-' not in package.name:
            remove(package)


def main() -> int:
    what, folders = sys.argv[1] if len(sys.argv) > 1 else '', sys.argv[2:]
    if what == 'settle' and not folders:
        print(f'{settle()} vendored files settled')
        return 0
    if what == 'trim' and folders:
        names = own_names(ROOT / 'Cargo.toml') | own_names(ROOT / 'iroh-helper' / 'Cargo.toml')
        for folder in map(pathlib.Path, folders):
            if folder.is_dir():
                before = size(folder)
                trim(folder, names)
                print(f'{folder}: {before / 1e6:.0f} MB, {size(folder) / 1e6:.0f} MB kept')
        trim_registry()
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main())
