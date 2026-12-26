#!/usr/bin/env python3
"""Sign Relay for Android with its own key, on the publisher's PC.

Android updates an app only to a package signed by the same key. Whoever has the
key can make a Relay that phones take for the real one, and if it is lost nobody
can update: everybody has to remove Relay and install it again. So it is made once,
stays in the publisher store beside the keys of publish-updates.py (locked by
Windows for this user on this PC), and has a backup somewhere else.

  python sign-android.py create-key --store STORE --backup NEW_FOLDER
  python sign-android.py sign --store STORE --package package.json \\
    --apk relay-android-release.apk --output NEW_FOLDER

`sign` gives NEW_FOLDER/Relay-Android.apk and package.json for
`publish-updates.py publish --channel android`. Nothing is uploaded.

The backup is a PKCS#12 file and the code that opens it. Keep the two apart. On a
new PC: `restore --store STORE --from relay-android-key.p12 --code-file code.txt`.

This makes an APK Signature Scheme v2 signature (Android 7 and newer), so neither
Java nor Android's tools are needed on this PC.
"""
import argparse
import datetime as dt
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import secrets
import struct
import sys

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa
from cryptography.hazmat.primitives.serialization import pkcs12

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))
spec = importlib.util.spec_from_file_location('publish_updates', ROOT / 'publish-updates.py')
publisher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(publisher)
require = publisher.require

KEY_FILE = 'android-signing.dpapi'
PURPOSE = 'relay-android-signing-v1'
CHUNK = 1024 * 1024
RSA_SHA256 = 0x0103
V2, PADDING = 0x7109871a, 0x42726577
MAGIC = b'APK Sig Block 42'
NAME = b'Relay for Android'


def new_key():
    key = rsa.generate_private_key(public_exponent=65537, key_size=3072)
    name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, 'Relay')])
    now = dt.datetime.now(dt.timezone.utc)
    certificate = (x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key())
                   .serial_number(x509.random_serial_number()).not_valid_before(now - dt.timedelta(days=1))
                   .not_valid_after(now + dt.timedelta(days=40 * 365)).sign(key, hashes.SHA256()))
    return key, certificate


def fingerprint(certificate):
    return certificate.fingerprint(hashes.SHA256()).hex()


def sized(data):
    return struct.pack('<I', len(data)) + data


def sections(source):
    """Where the list of files and the end record of an unsigned package begin."""
    size = source.seek(0, 2)
    tail = min(size, 65535 + 22)
    source.seek(size - tail)
    raw = source.read(tail)
    at = raw.rfind(b'PK\x05\x06')
    require(at >= 0 and len(raw) - at >= 22, 'This is not a package for Android.')
    length, start = struct.unpack('<II', raw[at + 12:at + 20])
    end = size - tail + at
    require(start + length == end and struct.unpack('<H', raw[at + 20:at + 22])[0] == len(raw) - at - 22,
            'The package is damaged.')
    source.seek(max(0, start - 16))
    require(source.read(16) != MAGIC, 'The package is signed already. Build it with RELAY_KIND=release.')
    return start, end, raw[at:]


def content_digest(source, start, end, record):
    """APK Signature Scheme v2: one hash for each MiB of each part, and one over those."""
    chunks = []
    for first, last in ((0, start), (start, end)):
        source.seek(first)
        while first < last:
            block = source.read(min(CHUNK, last - first))
            require(block, 'The package ended early.')
            first += len(block)
            chunks.append(hashlib.sha256(b'\xa5' + struct.pack('<I', len(block)) + block).digest())
    # The end record names where the list of files begins. Without a signature
    # that is where the signature will be, as the scheme wants it.
    chunks.append(hashlib.sha256(b'\xa5' + struct.pack('<I', len(record)) + record).digest())
    return hashlib.sha256(b'\x5a' + struct.pack('<I', len(chunks)) + b''.join(chunks)).digest()


def signing_block(digest, key, certificate):
    algorithm = struct.pack('<I', RSA_SHA256)
    signed = (sized(sized(algorithm + sized(digest)))
              + sized(sized(certificate.public_bytes(serialization.Encoding.DER))) + sized(b''))
    signature = key.sign(signed, padding.PKCS1v15(), hashes.SHA256())
    public = key.public_key().public_bytes(serialization.Encoding.DER, serialization.PublicFormat.SubjectPublicKeyInfo)
    signer = sized(signed) + sized(sized(algorithm + sized(signature))) + sized(public)
    value = sized(sized(signer))
    pairs = struct.pack('<QI', len(value) + 4, V2) + value
    # As Android's own tool: the block fills whole pages.
    fill = -(8 + len(pairs) + 12 + 8 + 16) % 4096
    pairs += struct.pack('<QI', fill + 4, PADDING) + bytes(fill)
    size = struct.pack('<Q', len(pairs) + 24)
    return size + pairs + size + MAGIC


def sign(source, destination, key, certificate):
    """Writes the signed package; gives its SHA-256 and length."""
    start, end, record = sections(source)
    block = signing_block(content_digest(source, start, end, record), key, certificate)
    hashed, count = hashlib.sha256(), 0

    def write(data):
        nonlocal count
        destination.write(data)
        hashed.update(data)
        count += len(data)

    for first, last in ((0, start), (start, end)):
        source.seek(first)
        while first < last:
            data = source.read(min(CHUNK, last - first))
            first += len(data)
            write(data)
        if last == start:
            write(block)
    write(record[:16] + struct.pack('<I', start + len(block)) + record[20:])
    return hashed.hexdigest(), count


def save(store, key, certificate):
    publisher.write_new(store / KEY_FILE, publisher.dpapi(publisher.encoded({
        'purpose': PURPOSE,
        'key': key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                 serialization.NoEncryption()).decode('ascii'),
        'certificate': certificate.public_bytes(serialization.Encoding.PEM).decode('ascii')}), True))


def load(store):
    saved = publisher.decode(publisher.dpapi(publisher.read(store / KEY_FILE, 65536), False))
    require(saved['purpose'] == PURPOSE, 'This is not the key for Android.')
    return (serialization.load_pem_private_key(saved['key'].encode('ascii'), None),
            x509.load_pem_x509_certificate(saved['certificate'].encode('ascii')))


def sealed(key, certificate, code):
    return pkcs12.serialize_key_and_certificates(
        NAME, key, certificate, None, serialization.BestAvailableEncryption(code.encode('ascii')))


def opened(raw, code):
    key, certificate, _ = pkcs12.load_key_and_certificates(raw, code.strip().encode('ascii'))
    require(key is not None and certificate is not None and key.public_key() == certificate.public_key(),
            'The backup holds no usable key.')
    return key, certificate


def create(args):
    store, backup = publisher.local(args.store, False), publisher.local(args.backup)
    publisher.separate(store, backup)
    require(not (store / KEY_FILE).exists(), 'There is a key already. A second one would end all updates.')
    key, certificate = new_key()
    code = '-'.join(secrets.token_hex(3) for _ in range(6))
    publisher.make_directory(backup)
    # The backup comes first: a key without one is never in use.
    publisher.write_new(backup / 'relay-android-key.p12', sealed(key, certificate, code))
    publisher.write_new(backup / 'code.txt', code.encode('ascii') + b'\n')
    again, _ = opened(publisher.read(backup / 'relay-android-key.p12'), code)
    require(again.private_numbers() == key.private_numbers(), 'The backup could not be read back.')
    save(store, key, certificate)
    return {'status': 'key made; keep the backup and its code apart, away from this PC',
            'certificate_sha256': fingerprint(certificate)}


def restore(args):
    store = publisher.local(args.store, False)
    require(not (store / KEY_FILE).exists(), 'There is a key already.')
    key, certificate = opened(publisher.read(args.source), publisher.read(args.code_file, 4096).decode('ascii'))
    save(store, key, certificate)
    return {'status': 'key restored', 'certificate_sha256': fingerprint(certificate)}


def sign_package(args):
    store, output = publisher.local(args.store, False), publisher.local(args.output)
    publisher.separate(store, output)
    package = publisher.decode(publisher.read(args.package))
    build = package['client_build']
    publisher.require_main(build.get('git_revision'), build.get('git_dirty'))
    key, certificate = load(store)
    publisher.make_directory(output)
    name = publisher.KINDS['android-arm64'][2]
    with publisher.local(args.apk, False).open('rb') as source, (output / name).open('xb') as destination:
        digest, count = sign(source, destination, key, certificate)
        destination.flush()
        os.fsync(destination.fileno())
    package['assets'] = {name: {'sha256': digest, 'bytes': count}}
    publisher.write_new(output / 'package.json', publisher.encoded(package))
    return {'status': 'signed; not uploaded', 'sha256': digest, 'bytes': count,
            'certificate_sha256': fingerprint(certificate)}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    one = commands.add_parser('create-key', help='Once: make the key and its backup')
    one.add_argument('--backup', required=True, help='A new folder; move it away from this PC afterwards')
    two = commands.add_parser('restore', help='Take the key from its backup')
    two.add_argument('--from', dest='source', required=True)
    two.add_argument('--code-file', required=True)
    three = commands.add_parser('sign', help='Sign the package of a release')
    three.add_argument('--apk', required=True)
    three.add_argument('--package', required=True, help='package.json that was built with it')
    three.add_argument('--output', required=True)
    for command in (one, two, three):
        command.add_argument('--store', required=True)
    args = parser.parse_args()
    try:
        require(os.name == 'nt', "The key is locked by Windows on the publisher's PC.")
        result = {'create-key': create, 'restore': restore, 'sign': sign_package}[args.command](args)
        print(json.dumps(result, indent=2))
    except publisher.PublisherError as error:
        parser.exit(1, f'Stopped: {error}\n')
    except Exception as error:
        # Never a traceback, which could show the key.
        parser.exit(1, f'Stopped ({type(error).__name__}). Nothing that was there before was changed.\n')


if __name__ == '__main__':
    main()
