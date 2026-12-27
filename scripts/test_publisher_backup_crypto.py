"""Portable, passphrase-wrapped publisher backup: crypto and store round-trip.

Runs on any platform: the Windows-only DPAPI and path helpers are replaced with
local stand-ins, exactly like the other pure publisher regressions. The seeds
below are PUBLIC TEST MATERIAL, never real publisher keys.
"""
import base64
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

crypto = importlib.util.module_from_spec(
    importlib.util.spec_from_file_location('pbc', Path(__file__).with_name('publisher_backup_crypto.py')))
importlib.util.spec_from_file_location('pbc', Path(__file__).with_name('publisher_backup_crypto.py')).loader.exec_module(crypto)

spec = importlib.util.spec_from_file_location('relay_publish_updates', Path(__file__).with_name('publish-updates.py'))
publisher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(publisher)

PASS = 'correct horse battery staple'


class CryptoTests(unittest.TestCase):
    def test_round_trip_and_tamper_and_weak_passphrase(self):
        data = b'{"root_seeds":["ab"],"online":{}}' * 4
        blob = crypto.seal(data, PASS)
        self.assertEqual(crypto.open_backup(blob, PASS), data)
        with self.assertRaises(InvalidTag):
            crypto.open_backup(blob, 'wrong passphrase here')
        broken = bytearray(blob)
        broken[-1] ^= 1
        with self.assertRaises(InvalidTag):
            crypto.open_backup(bytes(broken), PASS)
        with self.assertRaises(ValueError):
            crypto.seal(data, 'short')

    def test_crafted_kdf_parameters_are_refused(self):
        blob = crypto.seal(b'secret', PASS)
        offset = len(crypto.MAGIC)
        (size,) = __import__('struct').unpack('>I', blob[offset:offset + 4])
        header = json.loads(blob[offset + 4:offset + 4 + size])
        header['kdf']['n'] = 2 ** 30
        forged = json.dumps(header, sort_keys=True, separators=(',', ':')).encode()
        crafted = crypto.MAGIC + __import__('struct').pack('>I', len(forged)) + forged + blob[offset + 4 + size:]
        with self.assertRaises(ValueError):
            crypto.open_backup(crafted, PASS)


class StoreRoundTripTests(unittest.TestCase):
    def _store(self, root, tmp):
        keys = [Ed25519PrivateKey.from_private_bytes(bytes([n]) * 32) for n in range(1, 6)]
        online = dict(zip(publisher.ROLES, keys[2:]))
        store = Path(tmp) / 'store'
        store.mkdir()
        (store / 'roots').mkdir()
        for index, key in enumerate(keys[:2], 1):
            (store / f'root-{index}.dpapi').write_bytes(
                publisher.ROOT_SEED_PREFIX + publisher.seed(key))
        (store / 'roots' / '1.root.json').write_bytes(root)
        state = {'schema': 1, 'purpose': 'relay-update-publisher-v1',
                 'initial_root_sha256': publisher.digest(root),
                 'keys': {role: publisher.seed(key).hex() for role, key in online.items()},
                 'channels': {}}
        (store / 'online.dpapi').write_bytes(publisher.encoded(state))
        return store, state

    def test_export_then_import_restores_every_secret(self):
        now = __import__('datetime').datetime(2026, 10, 25, 12, tzinfo=__import__('datetime').timezone.utc)
        keys = [Ed25519PrivateKey.from_private_bytes(bytes([n]) * 32) for n in range(1, 6)]
        root = publisher.root_metadata(keys[:2], dict(zip(publisher.ROLES, keys[2:])), now)
        prompts = iter([PASS, PASS, PASS])
        with tempfile.TemporaryDirectory() as tmp, \
                mock.patch.object(publisher, 'local', lambda value, missing=True: Path(value)), \
                mock.patch.object(publisher, 'dpapi', lambda raw, protect: raw), \
                mock.patch.object(publisher, 'restrict_store', lambda path: None), \
                mock.patch.object(publisher.getpass, 'getpass', lambda prompt='': next(prompts)):
            store, state = self._store(root, tmp)
            backup = Path(tmp) / 'keys.relaybackup'
            result = publisher.export_backup(type('A', (), {'store': str(store), 'output': str(backup)}))
            self.assertEqual(result['root_sha256'], state['initial_root_sha256'])
            self.assertTrue(backup.exists())
            # Wrong passphrase on restore is rejected and leaves no store behind.
            wrong = Path(tmp) / 'restore-wrong'
            with mock.patch.object(publisher.getpass, 'getpass', lambda prompt='': 'definitely wrong pass'):
                with self.assertRaises(InvalidTag):
                    publisher.import_backup(type('A', (), {'store': str(wrong), 'input': str(backup)}))
            self.assertFalse(wrong.exists() or (Path(tmp) / 'restore-wrong').exists() and any((Path(tmp) / 'restore-wrong').iterdir()))
            # Correct passphrase restores byte-identical secret files.
            restore = Path(tmp) / 'restore'
            with mock.patch.object(publisher.getpass, 'getpass', lambda prompt='': PASS):
                publisher.import_backup(type('A', (), {'store': str(restore), 'input': str(backup)}))
            for name in ('online.dpapi', 'root-1.dpapi', 'root-2.dpapi', 'roots/1.root.json'):
                self.assertEqual((restore / name).read_bytes(), (store / name).read_bytes(), name)


if __name__ == '__main__':
    unittest.main()
