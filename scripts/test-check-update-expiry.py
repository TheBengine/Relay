"""Pure checks for check-update-expiry.py; uses a fake git reader."""
import datetime as dt
import importlib.util
import json
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location(
    'expiry', Path(__file__).resolve().parent / 'check-update-expiry.py')
expiry = importlib.util.module_from_spec(spec)
spec.loader.exec_module(expiry)
NOW = dt.datetime(2026, 12, 10, tzinfo=dt.timezone.utc)


def files(short, root='2027-10-25T00:00:00Z'):
    body = lambda when: json.dumps({'signed': {'expires': when}}).encode()
    return {f'updates/beta/metadata/{role}': body(short) for role in ('timestamp.json', 'snapshot.json', 'targets.json')} | {
        'updates/beta/metadata/root.json': body(root)}


class ExpiryTests(unittest.TestCase):
    def run_with(self, data, days=10):
        expiry.show = lambda ref, path: data.get(path)
        return expiry.report('x', NOW, days)

    def test_fresh_metadata_passes(self):
        lines, problems = self.run_with(files('2027-01-07T10:32:12Z'))
        self.assertEqual(problems, [])
        self.assertEqual(len(lines), 4)

    def test_close_expiry_warns(self):
        _, problems = self.run_with(files('2026-12-15T00:00:00Z'))
        self.assertEqual(len(problems), 3)

    def test_root_warns_four_months_ahead(self):
        _, problems = self.run_with(files('2027-01-07T00:00:00Z', root='2027-03-01T00:00:00Z'))
        self.assertEqual(problems, ['beta/root.json expires in 81.0 days (2027-03-01)'])

    def test_nothing_published_is_a_problem(self):
        self.assertTrue(self.run_with({})[1])


if __name__ == '__main__':
    unittest.main()
