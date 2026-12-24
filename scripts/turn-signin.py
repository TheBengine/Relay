#!/usr/bin/env python3
"""Write a sign-in for Cloudflare's TURN service, good for a day, to a file.

    python scripts/turn-signin.py turn-key.txt turn.json

The first file holds the key ID and the secret key, one on each line. Start
Relay on the PC that hosts with RELAY_TURN_FILE set to the full path of the
second. Relay removes that file when it takes it, so each run of this script allows
5 GB once. Neither the key nor the sign-in is printed.
"""
import argparse
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request

SERVICE = 'https://rtc.live.cloudflare.com'
VALID_SECS = 24 * 60 * 60
# Relay stops by itself after this much, both ways together.
MOST_BYTES = 5_000_000_000


def read_key(path):
    # Notepad may add a byte order mark, and people may write "Key ID: ...".
    lines = [line.split(':')[-1].strip() for line in path.read_text(encoding='utf-8-sig').splitlines()]
    lines = [line for line in lines if line]
    if len(lines) != 2 or not all(re.fullmatch(r'[A-Za-z0-9._-]{1,256}', line) for line in lines):
        sys.exit('The key file must hold two lines: the key ID and the secret key.')
    return lines


def read_answer(answer):
    for server in answer['iceServers']:
        for url in server['urls']:
            found = re.fullmatch(r'turn:([^?]+)(\?transport=udp)?', url)
            if found and 'username' in server:
                address = found[1] if ':' in found[1] else found[1] + ':3478'
                return {'address': address, 'username': server['username'],
                        'password': server['credential'], 'valid_secs': VALID_SECS, 'most_bytes': MOST_BYTES}
    sys.exit('The answer holds no TURN server over UDP.')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('key', type=pathlib.Path)
    parser.add_argument('output', type=pathlib.Path)
    parser.add_argument('--service', default=SERVICE, help=argparse.SUPPRESS)
    args = parser.parse_args()
    key_id, secret = read_key(args.key)
    request = urllib.request.Request(
        f'{args.service}/v1/turn/keys/{key_id}/credentials/generate-ice-servers',
        data=json.dumps({'ttl': VALID_SECS}).encode(),
        headers={'Authorization': f'Bearer {secret}', 'Content-Type': 'application/json', 'User-Agent': 'Relay'})
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            sign_in = read_answer(json.load(response))
    except urllib.error.HTTPError as error:
        sys.exit(f'Cloudflare refused the key ({error.code}).')
    with os.fdopen(os.open(args.output, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), 'w') as file:
        json.dump(sign_in, file)
    print('Written. It works for 24 hours and 5 GB.')


if __name__ == '__main__':
    main()
