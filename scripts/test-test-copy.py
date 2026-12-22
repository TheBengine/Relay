"""Tries test-copy.py on folders: what is replaced, what is refused, and the way back."""
import contextlib
import importlib.util
import io
import lzma
import os
import pathlib
import sys
import tempfile
import unittest
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('test_copy', HERE / 'test-copy.py')
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


def archive(path, files):
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as out:
        for name, text in files.items():
            out.writestr(zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0)), text)


class Shelf:
    """GitHub's side: assets in a dictionary."""
    def __init__(self, folder):
        self.folder, self.assets = folder, {}

    def add(self, name, path):
        self.assets[name] = {'id': name, 'name': name, 'size': path.stat().st_size, 'created_at': '2026-01-01T00:00:00Z'}
        os.replace(path, self.folder / name)

    def build(self, name, commit, programs, page):
        files = {}
        for file, text in programs.items():
            asset, path = f'{file}-{text}.xz', self.folder / 'x'
            path.write_bytes(lzma.compress(f'{file} {text}'.encode() * 50))
            files[file] = {'asset': asset, 'bytes': path.stat().st_size, 'sha256': tool.digest(path)}
            self.add(asset, path)
        path = self.folder / 'x'
        archive(path, page)
        asset = f'web-{tool.digest(path)[:8]}.zip'
        files['web.zip'] = {'asset': asset, 'bytes': path.stat().st_size, 'sha256': tool.digest(path)}
        self.add(asset, path)
        tool.save_json(path, {'schema': 1, 'name': name, 'commit': commit, 'files': files,
                              'tools': {'tools/test-copy.py': '# new\n', '../outside.py': 'no'}})
        self.add(f'{name}.json', path)


class TestCopy(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = pathlib.Path(folder.name)
        self.copy = self.root / 'copy'
        self.dist = self.copy / 'Relay' / 'dist'
        self.dist.mkdir(parents=True)
        (self.dist / 'relay.exe').write_text('from an old kit')
        (self.copy / 'profile').mkdir()
        (self.copy / 'profile' / 'mine').write_text('kept')
        (self.root / 'shelf').mkdir()
        self.shelf = Shelf(self.root / 'shelf')
        self.taken = []
        page = {f'assets/{n}.js': f'file {n}' * 40 for n in range(20)}
        self.shelf.build('main', 'a' * 40, {'relay.exe': 'one', 'relay-iroh.exe': 'one'}, page | {'index.html': 'one'})
        self.shelf.build('pr-80', 'b' * 40, {'relay.exe': 'two', 'relay-iroh.exe': 'one'}, page | {'index.html': 'two', 'new.js': 'n'})

        def take(asset, path):
            self.taken.append(asset['name'])
            path.write_bytes((self.shelf.folder / asset['name']).read_bytes())
        for name, value in (('shelf', lambda: 1), ('on_shelf', lambda _: self.shelf.assets), ('take', take)):
            original = getattr(tool, name)
            setattr(tool, name, value)
            self.addCleanup(setattr, tool, name, original)

    def run_tool(self, *arguments):
        old, sys.argv = sys.argv, ['test-copy.py', *map(str, arguments)]
        said = io.StringIO()
        try:
            with contextlib.redirect_stdout(said):
                tool.main()
        finally:
            sys.argv = old
        return said.getvalue()

    def holds(self, program, page):
        self.assertEqual((self.dist / 'relay.exe').read_text(), f'relay.exe {program}' * 50)
        with zipfile.ZipFile(self.dist / 'web.zip') as web:
            self.assertEqual(web.read('index.html').decode(), page)
        self.assertEqual((self.copy / 'profile' / 'mine').read_text(), 'kept')

    def test_only_what_differs_is_fetched_and_the_way_back(self):
        self.run_tool('update', self.copy, 'main')
        self.holds('one', 'one')
        self.assertFalse((self.root / 'outside.py').exists())
        self.taken.clear()
        said = self.run_tool('update', self.copy, 'pr-80')
        self.holds('two', 'two')
        self.assertNotIn('relay-iroh.exe-one.xz', self.taken)
        self.assertIn('Replaced: relay.exe, web.zip', said)
        self.taken.clear()
        self.assertIn('no program files', self.run_tool('update', self.copy, 'pr-80'))
        self.assertEqual(self.taken, ['pr-80.json'])
        self.run_tool('update', self.copy, 'main')
        self.run_tool('back', self.copy)
        self.holds('two', 'two')
        self.assertIn('pr-80', self.run_tool('show', self.copy))

    def test_back_to_the_kit_it_came_from(self):
        self.run_tool('update', self.copy, 'main')
        self.run_tool('back', self.copy)
        self.assertEqual((self.dist / 'relay.exe').read_text(), 'from an old kit')
        self.assertFalse((self.dist / 'web.zip').exists())

    def test_sent_changes(self):
        self.run_tool('update', self.copy, 'main')
        sent = self.root / 'sent'
        self.run_tool('fetch', 'pr-80', '--to', sent, '--instead-of', 'main')
        names = {path.name for path in sent.iterdir()}
        self.assertEqual(names, {'index.json', 'test-copy.py', 'relay.exe-two.xz', 'web-changes.zip'})
        with zipfile.ZipFile(sent / 'web-changes.zip') as web:
            self.assertEqual(sorted(web.namelist()), ['index.html', 'new.js'])
        self.run_tool('update', self.copy, '--from', sent)
        self.holds('two', 'two')
        with zipfile.ZipFile(self.dist / 'web.zip') as web:
            self.assertEqual(len(web.namelist()), 22)

    def test_sent_in_parts_and_a_part_missing(self):
        sent = self.root / 'sent'
        self.run_tool('fetch', 'main', '--to', sent)
        for path in list(sent.glob('*.xz')) + list(sent.glob('*.zip')):
            data = path.read_bytes()
            for number, start in enumerate(range(0, len(data), 100)):
                (sent / f'{path.name}.part{number:02}').write_bytes(data[start:start + 100])
            path.unlink()
        self.run_tool('update', self.copy, '--from', sent)
        self.holds('one', 'one')
        self.run_tool('back', self.copy)
        next(iter(sorted(sent.glob('relay.exe*.part00')))).unlink()
        with self.assertRaisesRegex(SystemExit, 'STOP.*Nothing was changed'):
            self.run_tool('update', self.copy, '--from', sent)
        self.assertEqual((self.dist / 'relay.exe').read_text(), 'from an old kit')
        self.assertFalse((self.copy / tool.NEW).exists())

    def test_changes_for_another_version_are_refused(self):
        sent = self.root / 'sent'
        self.run_tool('fetch', 'pr-80', '--to', sent, '--instead-of', 'main')
        with self.assertRaisesRegex(SystemExit, 'Nothing was changed'):
            self.run_tool('update', self.copy, '--from', sent)

    def test_a_running_relay_is_left_alone(self):
        tool_closed = tool.closed
        self.addCleanup(setattr, tool, 'closed', tool_closed)
        tool.closed = lambda files: tool_closed(files, seconds=0)
        real_open = open
        tool.open = lambda path, mode='r', *rest, **more: (_ for _ in ()).throw(PermissionError()) if mode == 'r+b' else real_open(path, mode, *rest, **more)
        self.addCleanup(delattr, tool, 'open')
        with self.assertRaisesRegex(SystemExit, 'still runs'):
            self.run_tool('update', self.copy, 'main')
        self.assertEqual((self.dist / 'relay.exe').read_text(), 'from an old kit')

    def test_built_here_and_changed_by_hand(self):
        self.run_tool('update', self.copy, 'main')
        built = self.root / 'built'
        built.mkdir()
        (built / 'relay.exe').write_text('mine')
        self.run_tool('update', self.copy, '--from', built)
        self.assertEqual((self.dist / 'relay.exe').read_text(), 'mine')
        (self.dist / 'relay-iroh.exe').write_text('swapped by hand')
        self.assertIn('CHANGED BY HAND', self.run_tool('show', self.copy))
        self.run_tool('update', self.copy, 'main')
        self.assertEqual((self.dist / 'relay-iroh.exe').read_text(), 'relay-iroh.exe one' * 50)
        self.holds('one', 'one')

    def test_an_installed_relay_is_refused(self):
        with self.assertRaisesRegex(SystemExit, 'not a test copy'):
            self.run_tool('update', self.root, 'main')

    def test_names_come_from_contents_that_exist(self):
        for file, places in tool.BUILT_FROM.items():
            for place in places:
                self.assertTrue((tool.ROOT / place).exists(), place)
        for source in tool.TOOLS.values():
            self.assertTrue((tool.ROOT / source).is_file(), source)
        names = {tool.built_name(file) for file in tool.BUILT_FROM}
        self.assertEqual(len(names), len(tool.BUILT_FROM))


if __name__ == '__main__':
    unittest.main()
