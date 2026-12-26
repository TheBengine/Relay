#!/usr/bin/env python3
"""Installs our TURN station on THIS machine and tries it. For GitHub's machines.

    sudo python3 scripts/test-turn-station.py --yes-change-this-machine

It replaces the firewall and coturn's settings, so never run it on a PC in use.
"""
import json
import pathlib
import secrets
import socket
import subprocess
import sys
import time

STATION = pathlib.Path(__file__).resolve().parent.parent / 'deploy/turn-station/station.py'
HOME = pathlib.Path('/var/lib/relay-station')


def run(*command, check=True):
    done = subprocess.run(command, capture_output=True, text=True)
    if check and done.returncode:
        raise SystemExit(f'{command}: {done.stdout[-3000:]}{done.stderr[-3000:]}')
    return done


def sent():
    run('relay-station', 'status')
    return sum(json.loads((HOME / 'sent.json').read_text()).values())


def answers(here):
    """systemd calls coturn started a moment before it listens."""
    for _ in range(20):
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as line:
                line.settimeout(0.5)
                line.connect((here, 3478))
                line.send(b'\x00\x01\x00\x00\x21\x12\xa4\x42' + secrets.token_bytes(12))
                line.recv(2048)
                return True
        except TimeoutError:
            pass
        except OSError:  # nobody listens yet
            time.sleep(0.5)
    return False


def carries():
    """Two clients send packets to each other through addresses lent to them."""
    here = run('hostname', '-I').stdout.split()[0]
    if not answers(here):
        print('coturn does not answer')
        return False
    secret = (HOME / 'secret').read_text()
    try:
        done = subprocess.run(['turnutils_uclient', '-y', '-n', '20', '-l', '1000', '-W', secret, here],
                              capture_output=True, text=True, timeout=25)
    except subprocess.TimeoutExpired:
        return False
    whole = 'Total lost packets 0 ' in done.stdout
    if not whole:
        print(done.stdout[-3000:], done.stderr[-3000:])
    return whole


def expect(what, right):
    print(('ok    ' if right else 'FAIL  ') + what, flush=True)
    if not right:
        print(run('journalctl', '-u', 'coturn', '-u', 'relay-station*', '-n', '60', '--no-pager', check=False).stdout)
        print(run('nft', 'list', 'ruleset', check=False).stdout)
        sys.exit(1)


def main():
    if sys.argv[1:] != ['--yes-change-this-machine']:
        sys.exit(__doc__)
    # The clients here run on the station itself, where the firewall drops what comes
    # from a port it lends out and goes to another. Linux may give them such a port.
    run('sysctl', '-w', 'net.ipv4.ip_local_port_range=32768 49151')
    print(run(sys.executable, str(STATION), 'setup', '--public-ip', '203.0.113.7').stdout.splitlines()[-1])
    for unit in ('coturn.service', 'relay-station.service', 'relay-station-count.timer'):
        expect(f'{unit} runs', run('systemctl', 'is-active', unit, check=False).stdout.strip() == 'active')
    expect('it carries packets', carries())
    # Local traffic is free and not counted, so something has to leave.
    before = sent()
    run('ping', '-c', '3', '-s', '1000', '-W', '1', run('sh', '-c', "ip route | awk '/default/{print $3;exit}'").stdout.strip(), check=False)
    after = sent()
    expect('it counts what leaves', after > before)

    run('relay-station', 'sign-in')
    expect('a sign-in is written for one owner', (HOME / 'turn.json').stat().st_mode & 0o777 == 0o600)
    secret = (HOME / 'secret').read_text()
    run('nft', 'delete', 'table', 'inet', 'relay_station')  # as after a start of the machine
    run('systemctl', 'restart', 'relay-station.service', 'coturn.service')
    expect('a start keeps the count and loads the firewall', sent() >= after and 'policy drop' in run('nft', 'list', 'table', 'inet', 'relay_station').stdout)
    run('relay-station', 'setup', '--public-ip', '203.0.113.7', '--monthly-gb', '100')
    expect('a second setup keeps the secret and the count', (HOME / 'secret').read_text() == secret and sent() >= after)

    closed = 'udp sport { 3478, 49152-50175 } drop'
    rules = lambda: run('nft', 'list', 'table', 'inet', 'relay_station').stdout
    kept = (HOME / 'sent.json').read_text()
    for what, text in (('a spent month', json.dumps({day: 100 * 10**9 for day in json.loads(kept)})), ('a damaged count', '{'), ('a missing count', None)):
        (HOME / 'sent.json').unlink()
        if text is not None:
            (HOME / 'sent.json').write_text(text)
        run('relay-station', 'tick')
        expect(f'{what} closes TURN', closed in rules())
        (HOME / 'sent.json').write_text(kept)
    run('relay-station', 'tick')
    expect('and it opens again', closed not in rules() and carries())


if __name__ == '__main__':
    main()
