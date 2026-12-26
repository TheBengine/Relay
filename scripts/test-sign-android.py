"""Checks for sign-android.py with a key made for the test. Android's own tool
judges the signature where it is installed, as on GitHub's machines."""
import importlib.util
import io
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location('sign_android', Path(__file__).with_name('sign-android.py'))
signing = importlib.util.module_from_spec(spec)
spec.loader.exec_module(signing)


def package():
    made = io.BytesIO()
    with zipfile.ZipFile(made, 'w') as files:
        files.writestr('AndroidManifest.xml', b'only for the test')
        files.writestr('lib/large', os.urandom(3 * signing.CHUNK + 17))
    return made


def official():
    tools = Path(os.environ.get('ANDROID_HOME', '/nowhere'), 'build-tools')
    found = sorted(tools.glob('*/apksigner')) if tools.is_dir() else []
    return found[-1] if found else None


class SigningTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.key, cls.certificate = signing.new_key()

    def verified(self, raw):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder, 'Relay.apk')
            path.write_bytes(raw)
            return subprocess.run([str(official()), 'verify', '--print-certs', '--min-sdk-version', '26', str(path)],
                                  capture_output=True, text=True)

    def test_the_package_stays_readable_and_says_its_true_size(self):
        source, signed = package(), io.BytesIO()
        digest, count = signing.sign(source, signed, self.key, self.certificate)
        self.assertEqual((digest, count), (signing.hashlib.sha256(signed.getvalue()).hexdigest(), len(signed.getvalue())))
        with zipfile.ZipFile(signed) as files, zipfile.ZipFile(source) as before:
            self.assertIsNone(files.testzip())
            self.assertEqual(files.namelist(), before.namelist())
        with self.assertRaisesRegex(signing.publisher.PublisherError, 'signed already'):
            signing.sign(signed, io.BytesIO(), self.key, self.certificate)

    @unittest.skipUnless(official(), "Android's tools are not installed")
    def test_androids_own_tool_accepts_it_and_sees_a_change(self):
        signed = io.BytesIO()
        signing.sign(package(), signed, self.key, self.certificate)
        answer = self.verified(signed.getvalue())
        self.assertEqual(answer.returncode, 0, answer.stderr)
        self.assertIn(signing.fingerprint(self.certificate), answer.stdout)
        changed = bytearray(signed.getvalue())
        changed[signing.CHUNK] ^= 1
        self.assertNotEqual(self.verified(bytes(changed)).returncode, 0)

    def test_the_backup_opens_only_with_its_code(self):
        raw = signing.sealed(self.key, self.certificate, 'abc-def')
        key, certificate = signing.opened(raw, 'abc-def\n')
        self.assertEqual(key.private_numbers(), self.key.private_numbers())
        self.assertEqual(certificate, self.certificate)
        with self.assertRaises(ValueError):
            signing.opened(raw, 'abc-deg')


if __name__ == '__main__':
    unittest.main()
