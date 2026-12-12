#!/usr/bin/env python3
"""Assemble the binary distribution that build-windows-installer.py consumes.

Layout (Relay.exe launcher, dist/*.exe, scripts/*.ps1, licenses/*, LAES-MIG.txt,
build-info.json, manifest.json) matches the 0.10.0 releases. relay.exe and
relay-server.exe come from a fresh cargo build; the separately built helpers
(livekit-server.exe, relay-network.exe, optional relay-iroh.exe) and their
licence texts come from --helpers, e.g. the payload of the previous release.

  python scripts/assemble-windows-payload.py --binaries <target>/x86_64-pc-windows-msvc/release \
      --launcher <Relay.exe> --helpers <previous payload>/Relay --webrtc-sdk <sdk> --output <new folder>

Then: build-windows-installer.py --payload <output> --manifest <output>/manifest.json
      --sequence <client_build.sequence> --require-build-identity ...
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent.parent
RUNTIME_SCRIPTS = ('hosting-paths.ps1', 'launch-stack.ps1', 'probe-host-network.ps1',
                   'public-host-config.ps1', 'shell-runtime.ps1', 'supervise-stack.ps1',
                   'import-community.ps1')
HELPERS = ('livekit-server.exe', 'relay-network.exe')
OPTIONAL_HELPERS = ('relay-iroh.exe',)
HELPER_LICENSES = ('LICENSE-MPL-2.0.txt', 'LICENSE-livekit.txt', 'relay-iroh-third-party.txt',
                   'relay-network-third-party.txt', 'relay-sfu-third-party.txt')
SOURCE_LICENSES = {'LICENSE-Relay.txt': 'LICENSE', 'LICENSE-Relay-prior-MIT.txt': 'LICENSES/MIT.txt',
                   'LICENSING.md': 'LICENSING.md', 'THIRD_PARTY_NOTICES.txt': 'THIRD_PARTY_NOTICES.txt'}


def sha256(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def git(*args):
    return subprocess.run(['git', '-C', str(ROOT), *args], check=True, capture_output=True,
                          text=True).stdout.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--binaries', required=True, help='Cargo release folder with relay.exe and relay-server.exe')
    parser.add_argument('--launcher', required=True, help='Relay.exe from scripts/build-launcher.ps1')
    parser.add_argument('--helpers', required=True, help='Folder with dist/<helper>.exe and licenses/ to reuse')
    parser.add_argument('--webrtc-sdk', required=True, help='LK_CUSTOM_WEBRTC SDK used for the client (LICENSE.md)')
    parser.add_argument('--output', required=True, help='New, empty payload folder')
    parser.add_argument('--without-iroh', action='store_true', help='Leave out relay-iroh.exe')
    parser.add_argument('--web-ui', help='web.zip from scripts/build-web-ui.sh --archive: relay.exe then starts '
                                         'in the new interface. Without it the classic window opens.')
    args = parser.parse_args()
    binaries, helpers, output = Path(args.binaries), Path(args.helpers), Path(args.output)
    if output.exists() and any(output.iterdir()):
        raise SystemExit('Choose a new, empty --output folder.')

    copies = {'Relay.exe': Path(args.launcher),
              'dist/relay.exe': binaries / 'relay.exe',
              'dist/relay-server.exe': binaries / 'relay-server.exe',
              'LAES-MIG.txt': ROOT / 'deploy/windows/LAES-MIG.txt',
              'licenses/LICENSE-libwebrtc.md': Path(args.webrtc_sdk) / 'LICENSE.md'}
    if args.web_ui:
        # Fluxer's client (AGPL-3.0-or-later) with Relay's changes; the notice
        # names its source and commit.
        copies['dist/web.zip'] = Path(args.web_ui)
        copies['licenses/NOTICE-fluxer-client.md'] = ROOT / 'ui/fluxer/NOTICE.md'
    for name in HELPERS + (() if args.without_iroh else OPTIONAL_HELPERS):
        copies['dist/' + name] = helpers / 'dist' / name
    for name in RUNTIME_SCRIPTS:
        copies['scripts/' + name] = ROOT / 'scripts' / name
    for name in HELPER_LICENSES:
        copies['licenses/' + name] = helpers / 'licenses' / name
    for name, source in SOURCE_LICENSES.items():
        copies['licenses/' + name] = ROOT / source
    missing = [str(source) for source in copies.values() if not source.is_file()]
    if missing:
        raise SystemExit('Missing payload inputs:\n  ' + '\n  '.join(missing))

    for name, source in copies.items():
        target = output / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)

    client = output / 'dist/relay.exe'
    client_build = json.loads(subprocess.run([str(client), '--build-info'], check=True, capture_output=True,
                                             text=True, timeout=60).stdout)
    policy = json.loads((ROOT / 'crates/relay-updater/publisher/policy.json').read_bytes())
    signed = policy.get('mode') == 'signed'
    build_info = {
        'version': client_build['version'],
        'source_commit': git('rev-parse', 'HEAD'),
        'source_dirty': bool(git('status', '--porcelain')),
        'source_sha256': client_build['source_sha256'],
        'client_sha256': sha256(client),
        'client_build': client_build,
        'authenticode_signed': False,
        'automatic_updates_enabled': signed,
        'updater_metadata_signed': signed,
        'updater_handoff': 'in-place-v2',
    }
    if signed:
        build_info.update({'updater_metadata_url': policy['metadata'], 'updater_targets_url': policy['targets'],
                           'updater_root_sha256': policy['root_sha256']})
    (output / 'build-info.json').write_text(json.dumps(build_info, indent=2) + '\n', encoding='utf-8')

    files = {name: {'sha256': sha256(output / name), 'bytes': (output / name).stat().st_size}
             for name in sorted(list(copies) + ['build-info.json'])}
    manifest = {'schema': 1, 'entry_point': 'Relay.exe', 'files': files}
    (output / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
    print(json.dumps({'payload': str(output), 'files': len(files), 'version': client_build['version'],
                      'sequence': client_build['sequence']}))


if __name__ == '__main__':
    main()
