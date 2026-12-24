"""Checks for changed-parts.py and ci-build-cache.py: nothing a job needs may be left out."""
import importlib.util
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace('-', '_'), HERE / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


parts, cache = load('changed-parts'), load('ci-build-cache')
WORKFLOW = (ROOT / '.github/workflows/ci.yml').read_text(encoding='utf-8')
FILES = subprocess.run(['git', '-C', str(ROOT), 'ls-files', '-z'], check=True, capture_output=True, text=True,
                       encoding='utf-8').stdout.split('\0')


def jobs():
    """part -> the text of the CI jobs it switches on"""
    found = {}
    for text in re.split(r'\n(?=  [a-z-]+:\n    name: )', WORKFLOW):
        for part in re.findall(r"needs\.changes\.outputs\.(\w+) == 'true'", text):
            found[part] = found.get(part, '') + text
    return found


class ChangedParts(unittest.TestCase):
    def test_examples(self):
        for paths, expected in (
            (['README.md', 'docs/voice-video.md'], set()),
            (['ui/fluxer/relay/screens/RelayAccountStart.tsx'], {'web', 'starts', 'server'}),
            (['crates/relay-client/src/rtc.rs'], {'client', 'starts'}),
            (['iroh-helper/src/calm.rs'], {'helpers', 'starts', 'docker'}),
            (['crates/relay-server/src/lib.rs', 'README.md'], {'client', 'server', 'starts', 'docker'}),
            (['Cargo.lock'], set(parts.ALL)),
            (['.github/workflows/ci.yml'], set(parts.ALL)),
            (['a-folder-nobody-knows/x'], set(parts.ALL)),
        ):
            self.assertEqual(parts.touched(paths), expected, paths)

    def test_every_part_has_a_job(self):
        self.assertEqual(set(jobs()), set(parts.ALL))
        for part in parts.ALL:
            self.assertIn(f'      {part}: ${{{{ steps.parts.outputs.{part} }}}}\n', WORKFLOW)

    def test_a_script_a_job_runs_starts_that_job(self):
        for part, text in jobs().items():
            for script in re.findall(r'(?<![\w/])scripts[/\\][\w.-]+\.(?:py|ps1|sh)', text):
                self.assertIn(part, parts.place(script.replace('\\', '/')), script)

    def test_a_script_loaded_by_such_a_script_does_too(self):
        for name, _ in parts.PLACES:
            if not (name.startswith('scripts/') and name.endswith('.py')):
                continue
            text = (ROOT / name).read_text(encoding='utf-8')
            for other in re.findall(r'''(?:HERE / |load\()["']([\w-]+)(?:\.py)?["']''', text):
                self.assertLessEqual(set(parts.place(name)), set(parts.place(f'scripts/{other}.py')), other)

    def test_a_crate_starts_the_jobs_of_the_crates_that_use_it(self):
        for manifest in ROOT.glob('crates/*/Cargo.toml'):
            user = set(parts.place(f'crates/{manifest.parent.name}/src/lib.rs'))
            for used in re.findall(r'path = "\.\./([\w-]+)"', manifest.read_text(encoding='utf-8')):
                self.assertLessEqual(user, set(parts.place(f'crates/{used}/src/lib.rs')), f'{used} in {manifest.parent.name}')

    def test_a_file_built_into_a_crate_from_outside_does_too(self):
        for name in FILES:
            if not (name.startswith('crates/') and name.endswith('.rs')):
                continue
            path = ROOT / name
            if not path.is_file():
                continue
            text = path.read_text(encoding='utf-8')
            for other in re.findall(r'include_(?:str|bytes)!\(\s*"((?:\.\./)+[^"]+)"', text):
                other = os.path.relpath(os.path.normpath(path.parent / other), ROOT).replace(os.sep, '/')
                if other.startswith('crates/'):
                    continue
                # The interface's files are read by the bridge's own tests only.
                needed = {'server'} if other.startswith('ui/') else set(parts.place(name))
                self.assertLessEqual(needed, set(parts.place(other)), f'{other} in {name}')

    def test_named_files_exist(self):
        for name, _ in parts.PLACES:
            self.assertTrue((ROOT / name).exists(), name)


class RealUpdate(unittest.TestCase):
    update = load('test-real-update')

    def test_what_starts_it_exists(self):
        for start in self.update.TOUCHED_BY:
            self.assertTrue(any(name.startswith(start) for name in FILES), start)

    def test_which_older_release(self):
        def release(tag, draft=False, prerelease=False):
            return {'tag_name': tag, 'draft': draft, 'prerelease': prerelease}
        listed = [release('v2.1.1'), release('v2.10.0'), release('v2.2.0', draft=True), release('v2.1.9', prerelease=True),
                  release('v2.0.12'), release('test-copies', draft=True), release('v2.0.9')]
        for source, wanted, expected in (((2, 1, 1), 'previous', 'v2.0.12'), ((2, 2, 0), 'previous', 'v2.1.1'),
                                         ((3, 0, 0), 'previous', 'v2.10.0'), ((3, 0, 0), 'v2.0.9', 'v2.0.9')):
            self.assertEqual(self.update.older_release(listed, source, wanted)['tag_name'], expected)


class BuildCache(unittest.TestCase):
    def test_own_builds_go_and_libraries_stay(self):
        names = {'relay-server', 'relay_server', 'relay'}
        with tempfile.TemporaryDirectory() as folder:
            target = pathlib.Path(folder)
            gone = ['debug/relay-server', 'debug/incremental/x/y', 'debug/deps/relay_server-0123456789abcdef',
                    'debug/deps/librelay_server-0123456789abcdef.rlib', 'debug/deps/relay-0123456789abcdef.exe',
                    'debug/build/relay-server-0123456789abcdef/output', 'debug/.fingerprint/relay-server-0123456789abcdef/x']
            kept = ['debug/deps/libserenity-0123456789abcdef.rlib', 'debug/deps/relay_iroh_like-0123456789abcdef.d',
                    'debug/build/webrtc-sys-0123456789abcdef/out/a.lib', 'debug/.fingerprint/webrtc-sys-0123456789abcdef/x',
                    'x86_64-pc-windows-msvc/fast/deps/livekit-0123456789abcdef.d', 'x86_64-pc-windows-msvc/fast/.fingerprint/livekit-0123456789abcdef/x']
            for name in gone + kept:
                (target / name).parent.mkdir(parents=True, exist_ok=True)
                (target / name).write_text('')
            cache.trim(target, names)
            for name in gone:
                self.assertFalse((target / name).exists(), name)
            for name in kept:
                self.assertTrue((target / name).exists(), name)

    def test_vendored_files_and_folders_get_the_same_time(self):
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            file = root / 'vendor/a/src/lib.rs'
            file.parent.mkdir(parents=True)
            file.write_text('')
            self.assertEqual(cache.settle(root), 1)
            for path in (file, file.parent, root / 'vendor/a', root / 'vendor'):
                self.assertEqual(path.stat().st_mtime, cache.SETTLED, path)


if __name__ == '__main__':
    unittest.main()
