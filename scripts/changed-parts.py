#!/usr/bin/env python3
"""Which parts of Relay does a change touch, and what has to be checked for it?

    python3 scripts/changed-parts.py                what my branch changes, against origin/main
    python3 scripts/changed-parts.py --run          run the checks for it on this Linux machine
    python3 scripts/changed-parts.py --base REF     against another commit
    python3 scripts/changed-parts.py --github       for CI: writes part=true/false to $GITHUB_OUTPUT

CI uses this for pull requests, so a change to the interface does not build the
Windows app, and a change to a text builds nothing. main always gets every
check, so what was merged is still tried together. A file nobody has placed
here counts as "touches everything": forgetting one costs time, not safety.
"""
from __future__ import annotations
import argparse
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]

# The CI jobs that can be left out. "No console windows" always runs.
PARTS = {
    'client': 'the Windows app, encrypted messages, and sharing with a slow friend',
    'server': 'the server and the bridge to the interface',
    'web': 'the interface',
    'starts': 'app, interface and server together',
    'helpers': 'the network helpers and the updater',
    'docker': 'the Linux server image',
}
ALL = tuple(PARTS)

# First match wins, so the narrow ones come first. A name that ends in "/" is a
# folder; everything else is one exact file.
PLACES: tuple[tuple[str, tuple[str, ...]], ...] = (
    # Shared Rust code
    ('crates/relay-protocol/', ('client', 'server', 'starts', 'helpers', 'docker')),
    ('crates/relay-crypto/', ('client', 'server', 'starts', 'helpers', 'docker')),
    ('crates/relay-updater/', ('client', 'starts', 'helpers')),
    # The client's tests run the real server inside the test.
    ('crates/relay-server/', ('client', 'server', 'starts', 'docker')),
    ('crates/relay-fluxer-bridge/', ('client', 'server', 'starts')),
    ('crates/relay-fluxer-dev/', ('server',)),
    ('crates/relay-audio-models/', ('client', 'starts')),
    ('crates/relay-client/', ('client', 'starts')),
    ('assets/security/', ('client', 'server', 'starts', 'docker')),
    ('vendor/serenity-0.12.5/', ('client', 'server', 'starts', 'docker')),
    ('vendor/', ('client', 'starts')),
    # The interface. The bridge's tests read two of its files.
    ('ui/window/docs/', ()),
    ('ui/', ('web', 'starts', 'server')),
    ('scripts/build-web-ui.sh', ('web', 'starts')),
    # The network helpers
    ('iroh-helper/', ('helpers', 'starts', 'docker')),
    ('network-helper/', ('helpers',)),
    ('deploy/linux/', ('docker',)),
    ('.dockerignore', ('docker',)),
    # Scripts that a CI job runs
    ('scripts/prepare-webrtc.ps1', ('client',)),
    ('scripts/fetch-webrtc.ps1', ('client',)),
    ('scripts/shell-runtime.ps1', ('client',)),
    ('scripts/hosting-paths.ps1', ('client',)),
    ('scripts/supervise-stack.ps1', ('client',)),
    ('scripts/test-supervisor-stop.ps1', ('client',)),
    ('scripts/test-host-shell-paths.py', ('client',)),
    ('scripts/web-ui-proof.py', ('starts',)),
    ('scripts/test-web-ui.py', ('starts',)),
    ('scripts/test-window-choice.py', ('starts',)),
    ('scripts/test-stay-signed-in.py', ('starts',)),
    ('scripts/test-iroh-join.py', ('starts',)),
    ('scripts/test-accounts-and-servers.py', ('starts',)),
    ('scripts/test-two-homes.py', ('helpers',)),
    ('scripts/test-turn-station.py', ('helpers',)),
    ('scripts/test-rtc-linux.py', ('client', 'helpers')),
    ('scripts/test-integration.py', ('client', 'helpers')),
    ('scripts/prepare-linux-rtc.sh', ('client', 'helpers')),
    # All jobs that build Rust use these.
    ('scripts/ci-build-cache.py', ALL),
    ('scripts/changed-parts.py', ALL),
    # Everything else in these places is for a person, a release on Windows or
    # the job that always runs.
    ('scripts/', ()),
    ('docs/', ()),
    ('LICENSES/', ()),
    ('deploy/turn-station/', ('helpers',)),
    ('deploy/windows/', ()),
    ('deploy/identity/', ()),
    ('deploy/sfu-security/', ()),
    ('.github/ISSUE_TEMPLATE/', ()),
    ('.github/codeql/', ()),
    ('.github/pull_request_template.md', ()),
    ('.github/workflows/codeql.yml', ()),
    ('.github/workflows/test-copy.yml', ()),
    # The Linux app has its own workflow.
    ('linux/', ()),
    ('.github/workflows/linux-app.yml', ()),
    # The Android app has its own workflow.
    ('android/', ()),
    ('.github/workflows/android-app.yml', ()),
    ('.github/workflows/update-metadata-watch.yml', ()),
    ('THIRD_PARTY_NOTICES.txt', ('docker',)),
    ('LICENSE', ('docker',)),
    ('.gitignore', ()),
    ('start-app.cmd', ()),
    ('start-server.cmd', ()),
    ('stop-server.cmd', ()),
    ('CODE_OF_CONDUCT.md', ()),
    ('COMPARISON.md', ()),
    ('CONTRIBUTING.md', ()),
    ('GUIDE.md', ()),
    ('LICENSING.md', ()),
    ('README.md', ()),
    ('SECURITY.md', ()),
    ('SIKKERHED.md', ()),
)

# What the parts mean on a Linux machine: the same commands as in ci.yml. The
# Windows app cannot be linked here, but nearly all of its code is compiled.
CARGO = ['cargo']
COMMANDS: dict[str, list[list[str]]] = {
    'server': [
        CARGO + ['clippy', '--locked', '-p', 'relay-server', '-p', 'relay-fluxer-bridge', '-p', 'relay-fluxer-dev',
                 '--all-targets', '--', '-D', 'warnings'],
        CARGO + ['test', '--locked', '-p', 'relay-server', '-p', 'relay-fluxer-bridge'],
    ],
    'helpers': [
        CARGO + ['test', '--locked', '--manifest-path', 'iroh-helper/Cargo.toml'],
        CARGO + ['test', '--locked', '-p', 'relay-updater', '-p', 'relay-protocol', '-p', 'relay-crypto'],
    ],
    'web': [['scripts/build-web-ui.sh', '--check']],
    'client': [
        CARGO + ['check', '--locked', '-p', 'relay-client', '--no-default-features', '--features', 'web-ui-loopback',
                 '--bin', 'relay-web'],
    ],
}


def place(path: str) -> tuple[str, ...]:
    for name, parts in PLACES:
        if path == name or (name.endswith('/') and path.startswith(name)):
            return parts
    return ALL


def touched(paths: list[str]) -> set[str]:
    return {part for path in paths for part in place(path)}


def git(*arguments: str) -> str:
    return subprocess.run(['git', '-C', str(ROOT), *arguments], check=True, capture_output=True, text=True,
                          encoding='utf-8').stdout


def changed(base: str, with_local: bool) -> list[str]:
    """Every path that differs, both names of a moved file included."""
    since = git('merge-base', base, 'HEAD').strip()
    listed = git('diff', '--name-only', '--no-renames', '-z', since, *(() if with_local else ('HEAD',)))
    if with_local:
        listed += git('ls-files', '--others', '--exclude-standard', '-z')
    return sorted({path for path in listed.split('\0') if path})


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', default='origin/main')
    parser.add_argument('--run', action='store_true', help='run the checks for the changed parts')
    parser.add_argument('--github', action='store_true', help='write the result for the CI jobs')
    parser.add_argument('--all', action='store_true', help='as if everything had changed')
    args = parser.parse_args()
    if args.all:
        parts = set(ALL)
    else:
        paths = changed(args.base, with_local=not args.github)
        parts = touched(paths)
        print(f'{len(paths)} changed files')
        for path in [path for path in paths if place(path) == ALL and not path.startswith('crates/')][:5]:
            print(f'  {path}: counts for everything')
    for part, meaning in PARTS.items():
        print(f'{"check" if part in parts else "  -  "}  {part:8} {meaning}')
    if args.github:
        with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
            for part in PARTS:
                output.write(f'{part}={"true" if part in parts else "false"}\n')
    if args.run:
        environment = os.environ | {'CMAKE_POLICY_VERSION_MINIMUM': '3.5'}
        environment.setdefault('RELAY_TEST_WORK_ROOT', '/tmp/relay-work')
        pathlib.Path(environment['RELAY_TEST_WORK_ROOT']).mkdir(parents=True, exist_ok=True)
        failed = []
        for part, commands in COMMANDS.items():
            for command in commands if part in parts else ():
                print('\n+', ' '.join(command), flush=True)
                if subprocess.run(command, cwd=ROOT, env=environment).returncode:
                    failed.append(' '.join(command))
        print('\n' + ('FAILED:\n  ' + '\n  '.join(failed) if failed else 'All checks for the changed parts passed.'))
        if parts & {'client', 'starts', 'docker'}:
            print('Still to come from CI: the Windows app, the sign-in run and the Linux image.')
        return bool(failed)
    return 0


if __name__ == '__main__':
    sys.exit(main())
