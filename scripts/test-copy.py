#!/usr/bin/env python3
"""One fixed test copy of Relay on a PC, updated with one command.

On the PC, with the test Relay closed:

    python test-copy.py update COPY pr-80         what pull request 80 would be, merged
    python test-copy.py update COPY main          the newest main
    python test-copy.py update COPY --from DIR    from files that were sent (see fetch), or built
                                                  on this PC: relay.exe, relay-iroh.exe, web.zip ...
    python test-copy.py back COPY                 the files from before the last update
    python test-copy.py show COPY                 what the copy holds now

COPY is the folder with Relay/dist/ in it. Only the program files that differ are
fetched and replaced, plus tools/. The profile of the test copy, the installed
Relay and everything else stay as they are, and nothing is replaced unless every
new file arrived whole and the test Relay is closed.

A PC without GitHub's `gh` gets the files from somewhere that has it:

    python3 test-copy.py fetch pr-80 --to DIR [--instead-of main] [--parts 9]

leaves out what the PC has already (it was updated to `main` before, say), sends
only the changed files of the interface, and cuts what is left into parts of 9 MB.
Send the whole folder and use `update COPY --from DIR`.

The builds come from .github/workflows/test-copy.yml. They are kept in a draft
on the repository's release page, which only people who may change the repository
can see: they are unsigned, not releases, and nobody is offered them.
The remaining commands (plan, put, index) belong to that workflow.
"""
from __future__ import annotations
import argparse
import calendar
import hashlib
import json
import lzma
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile

REPOSITORY = os.environ.get('GITHUB_REPOSITORY', 'TheBengine/Relay')
SHELF = 'Test copies (not a release)'
ROOT = pathlib.Path(__file__).resolve().parents[1]
RUST = ('Cargo.toml', 'Cargo.lock', '.cargo')
# What each file is built from. The name a build is kept under is made from the
# contents of these, so a file is built once and used by every change that
# does not touch it.
BUILT_FROM = {
    'relay.exe': RUST + ('vendor', 'crates/relay-audio-models', 'crates/relay-client', 'crates/relay-crypto',
                         'crates/relay-fluxer-bridge', 'crates/relay-protocol', 'crates/relay-updater',
                         'scripts/prepare-webrtc.ps1', 'scripts/fetch-webrtc.ps1'),
    'relay-server.exe': RUST + ('vendor/serenity-0.12.5', 'crates/relay-protocol', 'crates/relay-server',
                                'assets/security'),
    'relay-iroh.exe': ('.cargo', 'iroh-helper'),
    'relay-network.exe': ('network-helper',),
    'web.zip': ('ui', 'scripts/build-web-ui.sh', 'crates/relay-client/assets/relay.png'),
}
# Raised when the way of building changes without a change to the files above.
RECIPE = 1
TOOLS = {'tools/test-copy.py': 'scripts/test-copy.py', 'tools/drive.py': 'scripts/test-copy/drive.py',
         'tools/test-window.py': 'scripts/test-copy/test-window.py', 'tools/test-web-ui.py': 'scripts/test-web-ui.py',
         'tools/web-ui-proof.py': 'scripts/web-ui-proof.py'}
NAME = re.compile(r'main|pr-[1-9][0-9]{0,6}')
STATE, OLD, NEW = 'test-copy.json', 'before-update', 'update-in-progress'


def stop(message: str) -> None:
    sys.exit('STOP: ' + message)


def digest(path: pathlib.Path) -> str:
    with open(path, 'rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def save_json(path: pathlib.Path, value) -> None:
    path.write_text(json.dumps(value, indent=1, sort_keys=True) + '\n', encoding='utf-8')


def load_json(path: pathlib.Path):
    return json.loads(path.read_text(encoding='utf-8'))


# ---- the shelf: a draft release ----

def gh(*arguments: str, into: pathlib.Path | None = None):
    try:
        if into is None:
            return json.loads(subprocess.run(['gh', 'api', *arguments], check=True, capture_output=True).stdout or b'null')
        with open(into, 'wb') as file:
            subprocess.run(['gh', 'api', *arguments], check=True, stdout=file, stderr=subprocess.PIPE)
    except FileNotFoundError:
        stop('GitHub\'s program "gh" is not on this PC. Use --from with files that were sent.')
    except subprocess.CalledProcessError as error:
        stop(f'GitHub answered: {error.stderr.decode(errors="replace").strip()[:300]}')


def shelf() -> int | None:
    found = [release['id'] for page in (1, 2) for release in gh(f'repos/{REPOSITORY}/releases?per_page=100&page={page}')
             if release['draft'] and release['name'] == SHELF]
    return min(found, default=None)


def on_shelf(number: int | None) -> dict[str, dict]:
    found, page = {}, 1
    while number:
        listed = gh(f'repos/{REPOSITORY}/releases/{number}/assets?per_page=100&page={page}')
        # One that is still being sent has the state "starter".
        found.update({asset['name']: asset for asset in listed if asset['state'] == 'uploaded'})
        if len(listed) < 100:
            break
        page += 1
    return found


def take(asset: dict, path: pathlib.Path) -> None:
    gh(f'repos/{REPOSITORY}/releases/assets/{asset["id"]}', '-H', 'Accept: application/octet-stream', into=path)


def index(name: str, stored: dict[str, dict]) -> dict:
    if not NAME.fullmatch(name):
        stop('Name it "main" or "pr-" and the number of the pull request.')
    if f'{name}.json' not in stored:
        stop(f'There is no finished test build of {name}. See the "Test copy" run on its page at GitHub.')
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / 'index.json'
        take(stored[f'{name}.json'], path)
        return load_json(path)


def write(method: str, address: str, data: bytes | None = None, kind='application/json'):
    """CI only: its token may write."""
    request = urllib.request.Request(address, method=method, data=data, headers={
        'Authorization': f'Bearer {os.environ["GH_TOKEN"]}', 'Accept': 'application/vnd.github+json', 'Content-Type': kind})
    with urllib.request.urlopen(request, timeout=600) as answer:
        return json.loads(answer.read() or b'null')


def put_on_shelf(number: int, name: str, path: pathlib.Path) -> None:
    address = f'https://uploads.github.com/repos/{REPOSITORY}/releases/{number}/assets?name={urllib.parse.quote(name)}'
    try:
        write('POST', address, path.read_bytes(), 'application/octet-stream')
    except urllib.error.HTTPError as error:
        # Another run built the same thing at the same time.
        if error.code != 422 or name not in on_shelf(number):
            raise


# ---- for the workflow ----

def built_name(file: str) -> str:
    listed = subprocess.run(['git', '-C', str(ROOT), 'ls-tree', '-r', '-z', 'HEAD', '--', *BUILT_FROM[file]], check=True,
                            capture_output=True).stdout
    if file == 'web.zip':  # shows Relay's version
        listed += re.search(r'(?m)^version = "[^"]+"', (ROOT / 'Cargo.toml').read_text(encoding='utf-8'))[0].encode()
    key = hashlib.sha256(f'{RECIPE}\0'.encode() + listed).hexdigest()[:16]
    stem, dot, end = file.rpartition('.')
    return f'{stem}-{key}.zip' if end == 'zip' else f'{stem}-{key}.exe.xz'


def plan(_args) -> None:
    number = shelf()
    if number is None:
        number = write('POST', f'https://api.github.com/repos/{REPOSITORY}/releases', json.dumps({
            'tag_name': 'test-copies', 'name': SHELF, 'draft': True, 'prerelease': True,
            'body': 'Unsigned builds for trying a change, made and removed by CI. Not a release: never publish this draft. '
                    'See scripts/test-copy.py.'}).encode())['id']
    stored = on_shelf(number)
    missing = [file for file in BUILT_FROM if built_name(file) not in stored]
    print('to build:', ', '.join(missing) or 'nothing')
    with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
        output.write(f'missing={json.dumps(missing)}\n')


def put(args) -> None:
    file = args.file.name
    name, number = built_name(file), shelf()
    with tempfile.TemporaryDirectory() as folder:
        packed = args.file
        if not name.endswith('.zip'):
            packed = pathlib.Path(folder) / name
            with open(args.file, 'rb') as source, lzma.open(packed, 'wb', preset=6) as target:
                shutil.copyfileobj(source, target, 1 << 20)
        put_on_shelf(number, name, packed)
        print(f'{name}: {packed.stat().st_size / 1e6:.0f} MB')


def write_index(args) -> None:
    number = shelf()
    stored = on_shelf(number)
    files = {}
    for file in BUILT_FROM:
        name = built_name(file)
        if name not in stored:
            stop(f'{name} is missing.')
        files[file] = {'asset': name, 'bytes': stored[name]['size'], 'sha256': stored[name]['digest'].removeprefix('sha256:')}
    tools = {name: (ROOT / source).read_text(encoding='utf-8') for name, source in TOOLS.items()}
    commit = os.environ.get('SOURCE_COMMIT') or os.environ['GITHUB_SHA']
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / f'{args.name}.json'
        save_json(path, {'schema': 1, 'name': args.name, 'commit': commit, 'files': files, 'tools': tools})
        if path.name in stored:
            write('DELETE', f'https://api.github.com/repos/{REPOSITORY}/releases/assets/{stored[path.name]["id"]}')
        put_on_shelf(number, path.name, path)
    print(f'{args.name} is ready: python test-copy.py update COPY {args.name}')
    tidy(number)


def tidy(number: int) -> None:
    """Removes what no open pull request and not main uses any more."""
    stored = on_shelf(number)
    open_ones = {f'pr-{pull["number"]}.json' for page in (1, 2, 3)
                 for pull in gh(f'repos/{REPOSITORY}/pulls?state=open&per_page=100&page={page}')} | {'main.json'}
    used = set()
    for name in list(stored):
        if name.endswith('.json') and name in open_ones:
            used.add(name)
            used.update(entry['asset'] for entry in index(name.removesuffix('.json'), stored)['files'].values())
    for name, asset in stored.items():
        # A run that is under way may have just put its file here.
        age = time.time() - calendar.timegm(time.strptime(asset['created_at'], '%Y-%m-%dT%H:%M:%SZ'))
        if name not in used and age > 24 * 3600:
            write('DELETE', f'https://api.github.com/repos/{REPOSITORY}/releases/assets/{asset["id"]}')
            print('removed', name)


# ---- fetching ----

def fetch_one(entry: dict, stored: dict[str, dict], folder: pathlib.Path) -> pathlib.Path:
    path = folder / entry['asset']
    if entry['asset'] not in stored:
        stop(f'{entry["asset"]} is no longer kept. Start the "Test copy" run again.')
    print(f'fetching {entry["asset"]}, {entry["bytes"] / 1e6:.0f} MB')
    take(stored[entry['asset']], path)
    if digest(path) != entry['sha256']:
        stop(f'{entry["asset"]} did not arrive whole. Nothing was changed.')
    return path


def members(path: pathlib.Path) -> dict[str, tuple[int, int]]:
    with zipfile.ZipFile(path) as archive:
        return {info.filename: (info.CRC, info.file_size) for info in archive.infolist()}


def fetch(args) -> None:
    to = args.to
    if to.exists() and any(to.iterdir()):
        stop(f'{to} is not empty.')
    to.mkdir(parents=True, exist_ok=True)
    stored = on_shelf(shelf())
    wanted = index(args.name, stored)
    before = index(args.instead_of, stored)['files'] if args.instead_of else {}
    for file, entry in wanted['files'].items():
        old = before.get(file)
        if old and old['asset'] == entry['asset']:
            continue
        path = fetch_one(entry, stored, to)
        if file == 'web.zip' and old and old['asset'] in stored:
            # Nearly all of the interface's files stay the same.
            with tempfile.TemporaryDirectory() as folder:
                had = members(fetch_one(old, stored, pathlib.Path(folder)))
            changes = to / 'web-changes.zip'
            with zipfile.ZipFile(path) as new, zipfile.ZipFile(changes, 'w', zipfile.ZIP_DEFLATED) as out:
                for info in new.infolist():
                    if had.get(info.filename) != (info.CRC, info.file_size):
                        out.writestr(info, new.read(info))
            entry['changes'] = {'instead_of': old['asset'], 'sha256': digest(changes), 'names': list(members(path))}
            path.unlink()
    if args.parts:
        size = args.parts * 1_000_000
        for path in [path for path in to.iterdir() if path.stat().st_size > size]:
            with open(path, 'rb') as whole:
                for number, part in enumerate(iter(lambda: whole.read(size), b'')):
                    (to / f'{path.name}.part{number:02}').write_bytes(part)
            path.unlink()
    save_json(to / 'index.json', wanted)
    # So that a copy from before this script existed can use it.
    (to / 'test-copy.py').write_text(wanted['tools']['tools/test-copy.py'], encoding='utf-8', newline='\n')
    print(f'{sum(path.stat().st_size for path in to.iterdir()) / 1e6:.1f} MB in {len(list(to.iterdir()))} files in {to}')


# ---- on the PC ----

def whole(folder: pathlib.Path, name: str, scratch: pathlib.Path) -> pathlib.Path | None:
    """The file, put together again if it came in parts."""
    if (folder / name).is_file():
        return folder / name
    parts = sorted(folder.glob(f'{name}.part[0-9][0-9]'))
    if not parts:
        return None
    with open(scratch / name, 'wb') as out:
        for part in parts:
            with open(part, 'rb') as piece:
                shutil.copyfileobj(piece, out, 1 << 20)
    return scratch / name


def unpack(path: pathlib.Path, target: pathlib.Path) -> None:
    with lzma.open(path) as source, open(target, 'wb') as out:
        shutil.copyfileobj(source, out, 1 << 20)


def put_together(old: pathlib.Path, changes: pathlib.Path, names: list[str], target: pathlib.Path) -> None:
    with zipfile.ZipFile(old) as had, zipfile.ZipFile(changes) as new, zipfile.ZipFile(target, 'w') as out:
        fresh = set(new.namelist())
        for name in names:
            source = new if name in fresh else had
            info = source.getinfo(name)
            copy = zipfile.ZipInfo(name, info.date_time)
            copy.compress_type, copy.external_attr = info.compress_type, info.external_attr
            out.writestr(copy, source.read(name))


def closed(files: list[pathlib.Path], seconds: float = 40) -> None:
    """Windows refuses to open a program for writing while it runs. The helpers
    need a moment after the window has closed."""
    end = time.monotonic() + seconds
    while True:
        try:
            for file in files:
                if file.exists():
                    open(file, 'r+b').close()
            return
        except OSError:
            if time.monotonic() > end:
                stop('The test Relay still runs. Close it first (tools/drive.py stop). Nothing was changed.')
            time.sleep(1)


def replace(copy: pathlib.Path, new: pathlib.Path, state: dict) -> list[str]:
    """Moves everything under `new` into the copy and keeps what was there."""
    names = sorted(path.relative_to(new).as_posix() for path in new.rglob('*') if path.is_file())
    closed([copy / name for name in names if not name.startswith('tools/')])
    keep = copy / OLD
    if keep.exists():
        shutil.rmtree(keep)
    keep.mkdir()
    if (copy / STATE).exists():
        shutil.copy2(copy / STATE, keep / STATE)
    save_json(keep / 'names.json', names)
    done = []
    try:
        for name in names:
            target = copy / name
            target.parent.mkdir(parents=True, exist_ok=True)
            if target.exists():
                (keep / name).parent.mkdir(parents=True, exist_ok=True)
                os.replace(target, keep / name)
            done.append(name)
            os.replace(new / name, target)
    except OSError as error:
        undo(copy, done)
        stop(f'{error}. The files from before are in place again.')
    save_json(copy / STATE, state)
    shutil.rmtree(new)
    return names


def undo(copy: pathlib.Path, names: list[str]) -> None:
    keep = copy / OLD
    for name in names:
        if (copy / name).exists():
            (copy / name).unlink()
        if (keep / name).exists():
            os.replace(keep / name, copy / name)
    if (copy / STATE).exists():
        (copy / STATE).unlink()
    if (keep / STATE).exists():
        os.replace(keep / STATE, copy / STATE)
    shutil.rmtree(keep)


def the_copy(folder: pathlib.Path) -> pathlib.Path:
    folder = folder.resolve()
    if not (folder / 'Relay' / 'dist' / 'relay.exe').is_file() or (folder / 'Relay' / 'dist' / 'Uninstall.exe').exists():
        stop(f'{folder} is not a test copy: Relay/dist/relay.exe is not in it.')
    return folder


def update(args) -> None:
    copy = the_copy(args.copy)
    dist = copy / 'Relay' / 'dist'
    if bool(args.name) == bool(args.source):
        stop('Say which build, such as pr-80 or main, or use --from.')
    has = load_json(copy / STATE) if (copy / STATE).exists() else {'files': {}}
    new = copy / NEW
    if new.exists():
        shutil.rmtree(new)
    (new / 'Relay' / 'dist').mkdir(parents=True)
    try:
        with tempfile.TemporaryDirectory(dir=copy) as folder:
            state = gather(args, has, dist, new, pathlib.Path(folder))
        names = replace(copy, new, state)
    finally:
        if new.exists():
            shutil.rmtree(new)
    changed = [name.rpartition('/')[2] for name in names if name.startswith('Relay/')]
    print(f'OK, the test copy is now {state["name"]} ({state["commit"][:12]}).')
    print('Replaced:', ', '.join(changed) if changed else 'no program files, it had them all')


def gather(args, has: dict, dist: pathlib.Path, new: pathlib.Path, scratch: pathlib.Path) -> dict:
    """Puts every file that differs, checked, in `new`. Changes nothing in the copy."""
    source = args.source
    if source and not (source / 'index.json').is_file():
        # Built on this PC.
        files = dict(has['files'])
        for file in (*BUILT_FROM, 'livekit-server.exe'):
            if (source / file).is_file():
                shutil.copy2(source / file, new / 'Relay' / 'dist' / file)
                files[file] = {'asset': 'built here', 'installed': digest(source / file)}
        if files == has['files']:
            stop(f'There is nothing for a test copy in {source}.')
        return {'schema': 1, 'name': 'built here', 'commit': 'unknown', 'files': files}
    stored = {} if source else on_shelf(shelf())
    wanted = load_json(source / 'index.json') if source else index(args.name, stored)
    files = {}
    for file, entry in wanted['files'].items():
        had, target = has['files'].get(file, {}), new / 'Relay' / 'dist' / file
        # What the list says is trusted only while the file is still that one.
        if had.get('asset') == entry['asset'] and (dist / file).is_file() and digest(dist / file) == had['installed']:
            files[file] = had
            continue
        changes = entry.get('changes')
        packed = whole(source, entry['asset'], scratch) if source else fetch_one(entry, stored, scratch)
        if packed is None and changes and (part := whole(source, 'web-changes.zip', scratch)):
            if had.get('asset') != changes['instead_of']:
                stop(f'The sent changes to {file} do not fit this copy. Fetch it without --instead-of. Nothing was changed.')
            if digest(part) != changes['sha256']:
                stop('web-changes.zip did not arrive whole. Nothing was changed.')
            put_together(dist / file, part, changes['names'], target)
        elif packed is None:
            stop(f'{entry["asset"]} was not sent, and this copy does not have it. Nothing was changed.')
        elif digest(packed) != entry['sha256']:
            stop(f'{entry["asset"]} did not arrive whole. Nothing was changed.')
        elif file.endswith('.zip'):
            shutil.copyfile(packed, target)
        else:
            unpack(packed, target)
        files[file] = {'asset': entry['asset'], 'installed': digest(target)}
    for name, text in wanted['tools'].items():
        if name not in TOOLS:
            continue
        (new / name).parent.mkdir(exist_ok=True)
        (new / name).write_text(text, encoding='utf-8', newline='\n')
    return {'schema': 1, 'name': wanted['name'], 'commit': wanted['commit'], 'files': files}


def back(args) -> None:
    copy = the_copy(args.copy)
    if not (copy / OLD / 'names.json').is_file():
        stop('There is no earlier version to go back to.')
    names = load_json(copy / OLD / 'names.json')
    closed([copy / name for name in names if not name.startswith('tools/')])
    undo(copy, names)
    print('The files from before the last update are back.')
    show(args)


def show(args) -> None:
    copy = the_copy(args.copy)
    if not (copy / STATE).exists():
        print('This copy was not made by test-copy.py yet; the first update replaces every file.')
        return
    state = load_json(copy / STATE)
    print(f'{state["name"]} ({state["commit"][:12]})')
    for file, entry in state['files'].items():
        path = copy / 'Relay' / 'dist' / file
        same = path.is_file() and digest(path) == entry['installed']
        print(f'  {file:20} {entry["asset"]}{"" if same else "   CHANGED BY HAND"}')


def main() -> None:
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(encoding='utf-8')
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True, metavar='COMMAND')

    def command(name, run, **options):
        found = commands.add_parser(name, **options)
        found.set_defaults(run=run)
        return found
    one = command('update', update, help='bring the test copy to a build')
    one.add_argument('copy', type=pathlib.Path)
    one.add_argument('name', nargs='?')
    one.add_argument('--from', dest='source', type=pathlib.Path)
    for name, run in (('back', back), ('show', show)):
        command(name, run).add_argument('copy', type=pathlib.Path)
    one = command('fetch', fetch, help='get the files for a PC without gh')
    one.add_argument('name')
    one.add_argument('--to', type=pathlib.Path, required=True)
    one.add_argument('--instead-of')
    one.add_argument('--parts', type=int, metavar='MB')
    command('plan', plan)
    command('put', put).add_argument('file', type=pathlib.Path)
    command('index', write_index).add_argument('name')
    args = parser.parse_args()
    args.run(args)


if __name__ == '__main__':
    main()
