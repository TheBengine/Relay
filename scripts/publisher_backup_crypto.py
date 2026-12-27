"""Passphrase-wrapped, portable export of the update publisher's secret keys.

The DPAPI store can only be opened by the same Windows user on the same PC.
A file sealed here is wrapped under a passphrase instead, so it can be opened
on any machine or user who knows the passphrase. That makes it a real
off-machine backup of the update-signing keys, not a copy that is useless
without the original Windows profile.

AES-256-GCM over a scrypt-derived key. No plaintext key is written to disk by
this module; the caller handles the DPAPI store. Pure crypto, no Windows API,
so it is unit-testable on any platform.
"""
import base64
import hashlib
import json
import secrets
import struct

from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from cryptography.hazmat.primitives.kdf.scrypt import Scrypt

MAGIC = b'RelayPublisherBackup\0v1\n'
FORMAT = 'relay-publisher-aes256gcm-scrypt-v1'
# scrypt work factor used when sealing: ~128 MiB, deliberately slow so a lost
# backup file cannot be brute-forced cheaply offline.
SCRYPT_N, SCRYPT_R, SCRYPT_P = 2**17, 8, 1
# Bounds enforced when opening a file, so a crafted header cannot force a huge
# scrypt allocation or an oversized read.
MAX_N, MAX_R, MAX_P = 2**20, 16, 4
MAX_BYTES = 8 * 1024 * 1024
MIN_PASSPHRASE = 12


def _is_power_of_two(value):
    return isinstance(value, int) and value > 1 and (value & (value - 1)) == 0


def _derive(passphrase, salt, n, r, p):
    if not isinstance(passphrase, str) or len(passphrase) < MIN_PASSPHRASE:
        raise ValueError(f'Passphrase must be at least {MIN_PASSPHRASE} characters')
    if not (_is_power_of_two(n) and n <= MAX_N and 1 <= r <= MAX_R and 1 <= p <= MAX_P):
        raise ValueError('Unsupported key-derivation parameters')
    return Scrypt(salt=salt, length=32, n=n, r=r, p=p).derive(passphrase.encode('utf-8'))


def seal(bundle, passphrase):
    """Return a portable, passphrase-wrapped blob for the secret `bundle` bytes."""
    if not isinstance(bundle, (bytes, bytearray)) or not 0 < len(bundle) <= MAX_BYTES:
        raise ValueError('Bundle outside the supported bound')
    salt, nonce = secrets.token_bytes(16), secrets.token_bytes(12)
    key = _derive(passphrase, salt, SCRYPT_N, SCRYPT_R, SCRYPT_P)
    header = {
        'format': FORMAT,
        'kdf': {'name': 'scrypt', 'n': SCRYPT_N, 'r': SCRYPT_R, 'p': SCRYPT_P,
                'salt': base64.b64encode(salt).decode('ascii')},
        'nonce': base64.b64encode(nonce).decode('ascii'),
        'bytes': len(bundle),
        'plaintext_sha256': hashlib.sha256(bundle).hexdigest(),
    }
    encoded = json.dumps(header, sort_keys=True, separators=(',', ':')).encode()
    encryptor = Cipher(algorithms.AES(key), modes.GCM(nonce)).encryptor()
    encryptor.authenticate_additional_data(MAGIC + encoded)
    body = encryptor.update(bytes(bundle)) + encryptor.finalize()
    return MAGIC + struct.pack('>I', len(encoded)) + encoded + body + encryptor.tag


def open_backup(blob, passphrase):
    """Authenticate and decrypt a blob from `seal`. Raises on a wrong passphrase
    or any tampering (GCM tag, then a plaintext hash check)."""
    if not isinstance(blob, (bytes, bytearray)) or blob[:len(MAGIC)] != MAGIC:
        raise ValueError('Unrecognized publisher backup')
    offset = len(MAGIC)
    size_bytes = blob[offset:offset + 4]
    if len(size_bytes) != 4:
        raise ValueError('Truncated backup header')
    (header_size,) = struct.unpack('>I', size_bytes)
    offset += 4
    if not 0 < header_size <= 16384:
        raise ValueError('Invalid backup header size')
    encoded = blob[offset:offset + header_size]
    if len(encoded) != header_size:
        raise ValueError('Truncated backup header')
    offset += header_size
    header = json.loads(encoded)
    kdf = header.get('kdf', {})
    size = header.get('bytes')
    if header.get('format') != FORMAT or kdf.get('name') != 'scrypt':
        raise ValueError('Unrecognized backup format')
    if not isinstance(size, int) or not 0 < size <= MAX_BYTES:
        raise ValueError('Invalid backup size')
    if len(blob) != offset + size + 16:
        raise ValueError('Invalid backup length')
    salt = base64.b64decode(kdf['salt'], validate=True)
    nonce = base64.b64decode(header['nonce'], validate=True)
    if len(salt) != 16 or len(nonce) != 12:
        raise ValueError('Invalid backup key metadata')
    key = _derive(passphrase, salt, kdf.get('n'), kdf.get('r'), kdf.get('p'))
    body = blob[offset:offset + size]
    tag = blob[offset + size:]
    decryptor = Cipher(algorithms.AES(key), modes.GCM(nonce, tag)).decryptor()
    decryptor.authenticate_additional_data(MAGIC + encoded)
    plain = decryptor.update(body) + decryptor.finalize()
    if hashlib.sha256(plain).hexdigest() != header['plaintext_sha256']:
        raise ValueError('Decrypted bundle hash mismatch')
    return plain
