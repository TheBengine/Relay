"""Pure checks for refresh-update-metadata.py; no keys, network or git."""
import datetime as dt
import importlib.util
import json
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location(
    'refresh', Path(__file__).resolve().parent / 'refresh-update-metadata.py')
refresh = importlib.util.module_from_spec(spec)
spec.loader.exec_module(refresh)


def signed(expires):
    return json.dumps({'signed': {'expires': expires}}).encode()


RELEASE = {'channel': 'beta', 'version': '0.10.0', 'sequence': '20261121202926',
           'installer_target': 'windows-x64/beta/Relay-0.10.0-20261121202926-Setup.exe',
           'installer_sha256': 'a' * 64, 'installer_bytes': 114054845}


class RefreshTests(unittest.TestCase):
    def test_due_uses_the_earliest_short_lived_role(self):
        now = dt.datetime(2026, 12, 8, tzinfo=dt.timezone.utc)
        self.assertTrue(refresh.due(signed('2026-12-21T20:49:03Z'), signed('2027-01-30T00:00:00Z'), now, 14)[0])
        self.assertFalse(refresh.due(signed('2027-01-01T00:00:00Z'), signed('2027-01-01T00:00:00Z'), now, 14)[0])
        self.assertTrue(refresh.due(signed('2027-01-01T00:00:00Z'), signed('2026-12-10T00:00:00Z'), now, 14)[0])

    def test_package_carries_exactly_what_publish_reads(self):
        package = refresh.package_for(RELEASE)
        self.assertEqual(package['client_build'], {'version': '0.10.0', 'sequence': '20261121202926'})
        self.assertEqual(package['assets']['Relay-Setup.exe'], {'sha256': 'a' * 64, 'bytes': 114054845})

    def test_the_phones_feed_names_its_own_file(self):
        package = refresh.package_for({**RELEASE, 'channel': 'android'})
        self.assertEqual(list(package['assets']), ['Relay-Android.apk'])
        self.assertEqual(refresh.PLATFORMS['android'], 'android-arm64')

    def test_tag_must_match_the_live_installer_exactly(self):
        row = {'tag': 'v0.10.0-preview.20261121.2', 'sha256': 'a' * 64, 'bytes': 114054845,
               'path': 'updates/beta/targets/' + RELEASE['installer_target']}
        self.assertEqual(refresh.release_tag({'targets': [row]}, 'beta', RELEASE), row['tag'])
        with self.assertRaises(refresh.RefreshError):
            refresh.release_tag({'targets': [dict(row, sha256='b' * 64)]}, 'beta', RELEASE)
        with self.assertRaises(refresh.RefreshError):
            refresh.release_tag({'targets': []}, 'beta', RELEASE)

    def test_only_signed_metadata_is_copied(self):
        names = ['1.root.json', 'root.json', 'snapshot.json', 'targets.json', 'timestamp.json']
        self.assertEqual(refresh.metadata_files(names), sorted(names))
        with self.assertRaises(refresh.RefreshError):
            refresh.metadata_files(names + ['index.html'])
        with self.assertRaises(refresh.RefreshError):
            refresh.metadata_files(['root.json', 'targets.json'])


if __name__ == '__main__':
    unittest.main()
