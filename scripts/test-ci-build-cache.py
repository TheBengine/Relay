#!/usr/bin/env python3
"""What CI keeps of a build, and which saved sets it deletes."""
from __future__ import annotations
import importlib.util
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('ci_build_cache', HERE / 'ci-build-cache.py')
saved = importlib.util.module_from_spec(spec)
spec.loader.exec_module(saved)

A, B, C = '0123456789abcdef', 'fedcba9876543210', 'aaaaaaaaaaaaaaaa'


def cache(key: str, day: int, ref: str = saved.MAIN) -> dict:
    return {'key': key, 'ref': ref, 'created_at': f'2026-12-{day:02}T00:00:00Z'}


class Replaced(unittest.TestCase):
    def keys(self, *caches: dict) -> list[str]:
        return [old['key'] for old in saved.replaced(list(caches))]

    def test_the_newest_of_each_build_stays(self):
        self.assertEqual(self.keys(
            cache(f'rust-v2-client-Windows-1.97.0-{A}-{A}', 1),
            cache(f'rust-v2-client-Windows-1.97.0-{A}-{B}', 3),
            cache(f'rust-v2-client-Windows-1.97.0-{C}-{A}', 2),
            cache(f'rust-v2-server-Linux-1.97.0-{A}-{A}', 1),
            cache('web-ui-' + A * 4, 1),
            cache('web-built-' + A * 4, 1),
            cache('web-built-' + B * 4, 2),
        ), [f'rust-v2-client-Windows-1.97.0-{C}-{A}', f'rust-v2-client-Windows-1.97.0-{A}-{A}', 'web-built-' + A * 4])

    def test_a_set_with_an_older_layout_is_replaced_too(self):
        self.assertEqual(self.keys(
            cache(f'rust-v1-client-Windows-1.97.0-{A}-{A}', 1),
            cache(f'rust-v2-client-Windows-1.97.0-{A}-{B}', 2),
        ), [f'rust-v1-client-Windows-1.97.0-{A}-{A}'])

    def test_a_branch_keeps_its_interface_but_no_libraries(self):
        branch = 'refs/pull/80/merge'
        self.assertEqual(self.keys(
            cache(f'rust-v1-server-Linux-1.97.0-{A}-{A}', 3, branch),
            cache('web-built-' + B * 4, 3, branch),
            cache('web-built-' + A * 4, 2),
        ), [f'rust-v1-server-Linux-1.97.0-{A}-{A}'])

    def test_what_other_tools_save_is_left_alone(self):
        self.assertEqual(self.keys(
            cache('setup-go-Linux-x64-' + A * 4, 1),
            cache('setup-go-Linux-x64-' + B * 4, 2),
            cache('buildkit-blob-1-sha256:' + A * 4, 1),
        ), [])


class Trim(unittest.TestCase):
    def test_libraries_stay_and_the_rest_goes(self):
        with tempfile.TemporaryDirectory() as folder:
            target = pathlib.Path(folder)
            for file in (
                f'debug/deps/libserde-{A}.rlib', f'debug/deps/librelay_server-{A}.rlib', 'debug/relay-server',
                f'debug/.fingerprint/serde-{A}/lib', f'debug/.fingerprint/relay-server-{A}/bin',
                'release/.fingerprint/none', 'cxxbridge/webrtc.h', 'tests/work/big', '.rustc_info.json',
            ):
                (target / file).parent.mkdir(parents=True, exist_ok=True)
                (target / file).write_text('x')
            saved.trim(target, {'relay-server', 'relay_server'})
            self.assertEqual(sorted(str(file.relative_to(target)) for file in target.rglob('*') if file.is_file()), [
                '.rustc_info.json', 'cxxbridge/webrtc.h', f'debug/.fingerprint/serde-{A}/lib', f'debug/deps/libserde-{A}.rlib',
                'release/.fingerprint/none'])


if __name__ == '__main__':
    unittest.main()
