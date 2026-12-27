#!/usr/bin/env python3
"""Re-sign the live update metadata before it expires; nothing else changes.

The signed timestamp and snapshot only last 30 days. When they lapse, every
installed Relay fails its update checks. This script renews them for the
release that is already live, using the existing DPAPI publisher store and
scripts/publish-updates.py, then commits only the metadata JSON files to a
gh-pages checkout. The Pages workflow deploys that push.

It refuses to publish if the re-signed release.json differs in any byte from
the live one, so it can never ship a new or changed release. It deletes its
own downloads and staging folders afterwards so runs don't pile up files.

Run on the Windows account that owns the store (DPAPI is per user + PC):
  python scripts/refresh-update-metadata.py --store D:/private/relay-publisher \
      --work D:/Projects/relay-build-targets/update-refresh \
      --pages D:/Projects/relay-build-targets/relay-gh-pages --push

Without --push it stages and commits locally and prints what it would push.
Use scripts/register-update-refresh.ps1 to run it daily.
"""
import argparse
import datetime as dt
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import urllib.request

ROLE_FILES = ('targets.json', 'snapshot.json', 'timestamp.json')
PLATFORMS = {**dict.fromkeys(('early', 'beta', 'stable'), 'windows-x64'), 'android': 'android-arm64'}
RELEASES = 'https://github.com/TheBengine/Relay/releases/download/'


class RefreshError(Exception):
    pass


def require(condition, message):
    if not condition:
        raise RefreshError(message)


def expires(raw):
    value = json.loads(raw)['signed']['expires']
    return dt.datetime.strptime(value, '%Y-%m-%dT%H:%M:%SZ').replace(tzinfo=dt.timezone.utc)


def due(timestamp_raw, snapshot_raw, now, min_days):
    """Refresh once either short-lived role has less than min_days left."""
    earliest = min(expires(timestamp_raw), expires(snapshot_raw))
    return earliest - now < dt.timedelta(days=min_days), earliest


def asset(channel):
    return 'Relay-Android.apk' if channel == 'android' else 'Relay-Setup.exe'


def package_for(release):
    """The fields publish-updates.py reads, rebuilt from the live release."""
    return {'client_build': {'version': release['version'], 'sequence': release['sequence']},
            'assets': {asset(release['channel']): {'sha256': release['installer_sha256'],
                                           'bytes': release['installer_bytes']}}}


def release_tag(large_targets, channel, release):
    path = f"updates/{channel}/targets/{release['installer_target']}"
    rows = [row for row in large_targets['targets'] if row['path'] == path]
    require(len(rows) == 1, 'The live installer has no unique release tag in .github/large-targets.json.')
    row = rows[0]
    require(row['sha256'] == release['installer_sha256'] and row['bytes'] == release['installer_bytes'],
            'large-targets.json and release.json disagree about the live installer.')
    return row['tag']


def metadata_files(names):
    """Only signed role files and numbered roots are copied to gh-pages."""
    allowed = set(ROLE_FILES) | {'root.json'}
    chosen = []
    for name in sorted(names):
        numbered = name.endswith('.root.json') and name.split('.')[0].isdigit()
        require(name in allowed or numbered, f'Unexpected staged metadata file: {name}')
        chosen.append(name)
    require(set(ROLE_FILES) <= set(chosen), 'Staged metadata is incomplete.')
    return chosen


def git(pages, *args, capture=False):
    result = subprocess.run(['git', '-C', str(pages), *args], check=True, timeout=300,
                            capture_output=capture, text=True)
    return result.stdout if capture else None


def committed(pages, path):
    """Exact committed bytes. The working tree may hold CRLF copies
    (core.autocrlf=true), which never match freshly signed LF metadata."""
    relative = path.relative_to(pages).as_posix()
    return subprocess.run(['git', '-C', str(pages), 'show', f'HEAD:{relative}'], check=True,
                          timeout=300, capture_output=True).stdout


def download(url,destination, expected_sha256, expected_bytes):
    request = urllib.request.Request(url, headers={'User-Agent': 'Relay-Metadata-Refresh'})
    digest, count = hashlib.sha256(), 0
    with urllib.request.urlopen(request, timeout=120) as response, destination.open('xb') as output:
        require(response.geturl().startswith('https://'), 'HTTPS download required.')
        while block := response.read(1024 * 1024):
            count += len(block)
            require(count <= expected_bytes, 'Release asset exceeds its signed length.')
            digest.update(block)
            output.write(block)
    require(count == expected_bytes and digest.hexdigest() == expected_sha256,
            'Downloaded installer does not match the live signed release.')


def load_publisher():
    path = Path(__file__).resolve().parent / 'publish-updates.py'
    sys.path.insert(0, str(path.parent))
    spec = importlib.util.spec_from_file_location('publish_updates', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def refresh(args):
    pages, work = Path(args.pages).resolve(), Path(args.work).resolve()
    require((pages / '.git').exists(), 'The --pages folder must be a git checkout of the gh-pages branch.')
    require(git(pages, 'rev-parse', '--abbrev-ref', 'HEAD', capture=True).strip() == 'gh-pages',
            'The --pages checkout must be on gh-pages.')
    require(git(pages, 'status', '--porcelain', capture=True).strip() == '',
            'The gh-pages checkout has local changes; nothing was touched.')
    git(pages, 'pull', '--ff-only', '--quiet', 'origin', 'gh-pages')

    metadata_dir = pages / 'updates' / args.channel / 'metadata'
    live_release_path = pages / 'updates' / args.channel / 'targets' / PLATFORMS[args.channel] / args.channel / 'release.json'
    now = dt.datetime.now(dt.timezone.utc)
    needed, earliest = due((metadata_dir / 'timestamp.json').read_bytes(),
                           (metadata_dir / 'snapshot.json').read_bytes(), now, args.min_days)
    if not needed and not args.force:
        print(json.dumps({'status': 'fresh', 'expires': earliest.isoformat()}))
        return 0

    live_release = committed(pages, live_release_path)
    release = json.loads(live_release)
    require(release['channel'] == args.channel, 'Live release.json is for another channel.')
    tag = release_tag(json.loads((pages / '.github/large-targets.json').read_text()), args.channel, release)

    work.mkdir(parents=True, exist_ok=True)
    run = work / ('run-' + now.strftime('%Y%m%d%H%M%S'))
    run.mkdir()
    try:
        (run / 'package.json').write_text(json.dumps(package_for(release)), encoding='utf-8')
        (run / 'notes.txt').write_bytes(release['notes'].encode('utf-8'))
        installer = run / 'Relay-Setup.exe'
        download(RELEASES + tag + '/' + asset(args.channel), installer,
                 release['installer_sha256'], release['installer_bytes'])

        publisher = load_publisher()
        output = run / 'output'
        publisher.publish(argparse.Namespace(
            store=args.store, output=str(output), channel=args.channel,
            package=str(run / 'package.json'), installer=str(installer),
            notes=str(run / 'notes.txt'), handoff=release['handoff']))

        repository = output / 'repository'
        staged_release = (repository / 'targets' / PLATFORMS[args.channel] / args.channel / 'release.json').read_bytes()
        require(staged_release == live_release,
                'The re-signed release.json differs from the live one; nothing was published.')
        names = metadata_files(p.name for p in (repository / 'metadata').iterdir())
        for name in names:
            if name != 'root.json' and name not in ROLE_FILES:
                live = metadata_dir / name
                require(live.exists() and committed(pages, live) == (repository / 'metadata' / name).read_bytes(),
                        f'Publisher root {name} differs from the live site; rotate roots manually.')
        for name in names:
            shutil.copyfile(repository / 'metadata' / name, metadata_dir / name)
        new_expiry = expires((metadata_dir / 'timestamp.json').read_bytes())
        git(pages, 'add', '--', *[str(metadata_dir / name) for name in names])
        git(pages, 'commit', '--quiet', '-m',
            f'Refresh signed {args.channel} update metadata (expires {new_expiry:%Y-%m-%d})')
        if args.push:
            git(pages, 'push', '--quiet', 'origin', 'gh-pages')
        print(json.dumps({'status': 'pushed' if args.push else 'committed locally, not pushed',
                          'channel': args.channel, 'expires': new_expiry.isoformat()}))
        return 0
    finally:
        # The installer copy is ~110 MB; never keep it. Signed metadata is on gh-pages.
        shutil.rmtree(run, ignore_errors=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--store', required=True, help='Existing DPAPI publisher store')
    parser.add_argument('--work', required=True, help='Scratch folder; each run cleans up after itself')
    parser.add_argument('--pages', required=True, help='Clean git checkout of the gh-pages branch')
    parser.add_argument('--channel', choices=tuple(PLATFORMS), default='beta')
    parser.add_argument('--min-days', type=int, default=14, help='Refresh when less than this many days remain')
    parser.add_argument('--force', action='store_true', help='Refresh even if metadata is still fresh')
    parser.add_argument('--push', action='store_true', help='Push the metadata commit to gh-pages')
    args = parser.parse_args()
    try:
        return refresh(args)
    except RefreshError as error:
        print('Refresh stopped: ' + str(error), file=sys.stderr)
    except Exception as error:
        # Like publish-updates.py: no traceback or locals that could hold key material.
        safe = type(error).__name__ == 'PublisherError' or isinstance(error, subprocess.CalledProcessError)
        print(f'Refresh stopped ({type(error).__name__})' + (': ' + str(error) if safe else '.'),
              file=sys.stderr)
    return 1


if __name__ == '__main__':
    sys.exit(main())
