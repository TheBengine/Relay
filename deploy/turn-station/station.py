#!/usr/bin/env python3
"""A TURN station of our own, for homes that cannot reach each other.

On a fresh Ubuntu 24.04 machine with a public IPv4 address:

    sudo python3 station.py setup [--monthly-gb 5000] [--public-ip ADDRESS]

It installs coturn, makes a secret, closes every port except SSH and TURN, turns
on automatic security updates and counts what the machine sends. The same file
works as a cloud-init script when a machine is created. Running it again keeps
the secret and the count.

    sudo relay-station status     what was sent in the last 31 days
    sudo relay-station sign-in    writes one for RELAY_TURN_FILE, 24 hours and 5 GB

RELAY_TURN_SECRET for the Friends server is in /var/lib/relay-station/secret.
Neither is ever printed.

The stop is in the kernel: past the limit the firewall drops what TURN sends, also
when this program does not run. A count that is missing or damaged counts as spent.
"""
import argparse
import base64
import fcntl
import hashlib
import hmac
import ipaddress
import json
import os
import pathlib
import secrets
import shutil
import socket
import subprocess
import sys
import time

HOME = pathlib.Path('/var/lib/relay-station')
PROGRAM = pathlib.Path('/usr/local/sbin/relay-station')
PORT = 3478
FIRST, LAST = 49152, 50175  # the addresses it lends
TABLE = 'relay_station'
GB = 1_000_000_000
DAYS = 31
MOST_GB = 8000  # Oracle's free tier allows 10,000 GB a month
VALID_SECS = 24 * 60 * 60
# Nobody may reach the machine itself or its provider's network through it. It lends
# IPv4 addresses only, and coturn 4.6 takes ranges of IPv6 to hold IPv4 ones as well.
# It always allows its own private address; the firewall takes care of that.
DENIED = ('0.0.0.0-0.255.255.255', '10.0.0.0-10.255.255.255', '100.64.0.0-100.127.255.255', '127.0.0.0-127.255.255.255',
          '169.254.0.0-169.254.255.255', '172.16.0.0-172.31.255.255', '192.0.0.0-192.0.0.255', '192.168.0.0-192.168.255.255',
          '198.18.0.0-198.19.255.255', '224.0.0.0-255.255.255.255')


def write(path, text, mode=0o644):
    """The whole file or the old one, also after a power cut."""
    path.parent.mkdir(parents=True, exist_ok=True)
    new = path.with_name(path.name + '.new')
    with os.fdopen(os.open(new, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, mode), 'w') as file:
        os.fchmod(file.fileno(), mode)
        file.write(text)
        file.flush()
        os.fsync(file.fileno())
    os.replace(new, path)


def read_days(text, today):
    """Bytes sent on each of the last days; None if it cannot be read."""
    try:
        days = {int(day): int(sent) for day, sent in json.loads(text).items()}
    except (ValueError, TypeError, AttributeError):
        return None
    if any(sent < 0 for sent in days.values()):
        return None
    return {day: sent for day, sent in days.items() if day >= today - DAYS}


def rules(left):
    """The firewall, with what TURN may still send."""
    ports = f'{{ {PORT}, {FIRST}-{LAST} }}'
    stop = f'quota over {left} bytes drop' if left > 0 else 'drop'
    return f'''table inet {TABLE}
delete table inet {TABLE}
table inet {TABLE} {{
  counter sent {{ }}
  chain arriving {{
    type filter hook input priority -10; policy drop;
    udp dport {ports} accept
    ct state established,related accept
    iifname "lo" accept
    meta l4proto {{ icmp, ipv6-icmp }} accept
    ip saddr 169.254.0.0/16 accept
    udp dport {{ 68, 546 }} accept
    tcp dport 22 accept
  }}
  chain leaving {{
    type filter hook output priority 300; policy accept;
    oifname "lo" udp sport {FIRST}-{LAST} udp dport != {FIRST}-{LAST} drop
    oifname "lo" accept
    udp sport {ports} {stop}
    counter name sent
  }}
}}
'''


def counted():
    """What was sent since the rules were loaded; nothing after a start."""
    found = subprocess.run(['nft', '-j', 'list', 'counter', 'inet', TABLE, 'sent'], capture_output=True, text=True)
    if found.returncode:
        return 0
    return next(item['counter']['bytes'] for item in json.loads(found.stdout)['nftables'] if 'counter' in item)


def tick(home=HOME):
    """Adds what was sent to the count and loads the firewall with the rest."""
    with open(home / 'lock', 'w') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        left = 0
        try:
            today = int(time.time()) // 86400
            limit = int((home / 'limit').read_text())
            days = read_days((home / 'sent.json').read_text(), today)
            if days is not None:
                days[today] = days.get(today, 0) + counted()
                write(home / 'sent.json', json.dumps(days))
                left = limit - sum(days.values())
        except (OSError, ValueError) as error:
            print(f'the count cannot be read, so TURN stays closed: {error}', file=sys.stderr)
        subprocess.run(['nft', '-f', '-'], input=rules(left), text=True, check=True)
    # Oracle's own images end their list with a rule that refuses everything else.
    if shutil.which('iptables'):
        rule = ['INPUT', '-p', 'udp', '-m', 'multiport', '--dports', f'{PORT},{FIRST}:{LAST}', '-j', 'ACCEPT']
        if subprocess.run(['iptables', '-C', *rule], capture_output=True).returncode:
            subprocess.run(['iptables', '-I', *rule], check=True)
    return left


def config(secret, public, private):
    lines = [f'listening-port={PORT}', f'min-port={FIRST}', f'max-port={LAST}', f'listening-ip={private}', f'relay-ip={private}',
             'realm=relay-station', 'use-auth-secret', f'static-auth-secret={secret}', 'fingerprint', 'stale-nonce=600',
             'total-quota=100', 'no-tcp', 'no-tls', 'no-dtls', 'no-tcp-relay', 'no-cli', 'no-multicast-peers', 'no-software-attribute',
             'no-rfc5780', 'log-file=stdout', 'simple-log']
    if public != private:
        lines.append(f'external-ip={public}/{private}')
    return '\n'.join(lines + [f'denied-peer-ip={part}' for part in DENIED]) + '\n'


def sign_in(secret, address, most_bytes=5 * GB, now=None):
    # SHA-1 is what TURN servers with a shared secret expect; HMAC does not need more.
    username = f'{int(now or time.time()) + VALID_SECS}:{secrets.token_hex(8)}'
    password = base64.b64encode(hmac.new(secret.encode(), username.encode(), hashlib.sha1).digest()).decode()
    return {'address': address, 'username': username, 'password': password, 'valid_secs': VALID_SECS, 'most_bytes': most_bytes}


def public_address():
    """What a STUN server on the internet sees."""
    for server in ('stun.cloudflare.com', 'stun.l.google.com'):
        for _ in range(3):
            asked = b'\x00\x01\x00\x00\x21\x12\xa4\x42' + secrets.token_bytes(12)
            try:
                with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as line:
                    line.settimeout(2)
                    line.sendto(asked, (server, 3478 if 'cloudflare' in server else 19302))
                    answer = line.recv(1500)
            except OSError:
                continue
            if answer[:2] != b'\x01\x01' or answer[4:20] != asked[4:]:
                continue
            at = 20
            while at + 4 <= len(answer):
                kind, size = int.from_bytes(answer[at:at + 2], 'big'), int.from_bytes(answer[at + 2:at + 4], 'big')
                if kind == 0x20 and size == 8:
                    return str(ipaddress.ip_address(bytes(a ^ b for a, b in zip(answer[at + 8:at + 12], asked[4:8]))))
                at += 4 + (size + 3) // 4 * 4
    sys.exit('The public address was not found. Run this again with --public-ip.')


def private_address():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as line:
        line.connect(('1.1.1.1', 9))  # sends nothing
        return line.getsockname()[0]


UNITS = {
    # Loads the firewall before coturn starts and counts once more at the end.
    'relay-station.service': f'''[Unit]
Description=Relay station: firewall and count
After=network-pre.target netfilter-persistent.service nftables.service
Before=coturn.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart={PROGRAM} tick
ExecStop={PROGRAM} tick

[Install]
WantedBy=multi-user.target
''',
    'relay-station-count.service': f'''[Unit]
Description=Relay station: count what was sent
After=relay-station.service

[Service]
Type=oneshot
ExecStart={PROGRAM} tick
''',
    'relay-station-count.timer': '''[Unit]
Description=Relay station: count every minute

[Timer]
OnBootSec=60
OnUnitActiveSec=60
AccuracySec=5

[Install]
WantedBy=timers.target
''',
    'coturn.service.d/relay.conf': '''[Unit]
Requires=relay-station.service
After=relay-station.service network-online.target
Wants=network-online.target

[Service]
Restart=always
RestartSec=5
''',
}


def setup(monthly_gb, public):
    if os.geteuid():
        sys.exit('Run it with sudo.')
    if not 1 <= monthly_gb <= MOST_GB:
        sys.exit(f'--monthly-gb must be 1 to {MOST_GB}.')
    environment = {**os.environ, 'DEBIAN_FRONTEND': 'noninteractive', 'NEEDRESTART_MODE': 'a'}
    # A new machine may still be updating itself.
    apt = ['apt-get', '-q', '-o', 'DPkg::Lock::Timeout=600']
    subprocess.run([*apt, 'update'], check=True, env=environment)
    # The package starts coturn with its own settings; not before the firewall is there.
    subprocess.run(['systemctl', 'mask', '--runtime', 'coturn'], check=True)
    try:
        subprocess.run([*apt, 'install', '-y', '--no-install-recommends', 'coturn', 'nftables', 'unattended-upgrades'], check=True, env=environment)
    finally:
        subprocess.run(['systemctl', 'unmask', '--runtime', 'coturn'], check=True)

    HOME.mkdir(mode=0o700, parents=True, exist_ok=True)
    if pathlib.Path(__file__).resolve() != PROGRAM:
        write(PROGRAM, pathlib.Path(__file__).read_text(), 0o755)
    if not (HOME / 'secret').exists():
        # Without a secret this is a first run. Later a missing count means spent.
        if not (HOME / 'sent.json').exists():
            write(HOME / 'sent.json', '{}', 0o600)
        write(HOME / 'secret', secrets.token_hex(32), 0o600)
    write(HOME / 'limit', str(monthly_gb * GB), 0o600)
    public = public or public_address()
    write(HOME / 'address', f'{public}:{PORT}')
    conf = pathlib.Path('/etc/turnserver.conf')
    write(conf, config((HOME / 'secret').read_text(), public, private_address()), 0o640)
    shutil.chown(conf, 'root', 'turnserver')
    write(pathlib.Path('/etc/apt/apt.conf.d/52-relay-station'), '''APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
Unattended-Upgrade::Automatic-Reboot "true";
Unattended-Upgrade::Automatic-Reboot-Time "04:00";
''')
    # The log names addresses, so it is not kept for long.
    write(pathlib.Path('/etc/systemd/journald.conf.d/relay-station.conf'), '[Journal]\nMaxRetentionSec=7day\nSystemMaxUse=200M\n')
    for name, text in UNITS.items():
        write(pathlib.Path('/etc/systemd/system') / name, text)
    for command in (['daemon-reload'], ['restart', 'systemd-journald'], ['enable', 'relay-station.service', 'coturn.service'],
                    ['restart', 'relay-station.service'], ['enable', '--now', 'relay-station-count.timer'], ['restart', 'coturn.service']):
        subprocess.run(['systemctl', *command], check=True)
    print(f'The station is ready at {public}:{PORT}. It stops at {monthly_gb} GB in {DAYS} days.')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('what', nargs='?', default='setup', choices=('setup', 'tick', 'status', 'sign-in'))
    parser.add_argument('--monthly-gb', type=int, default=5000)
    parser.add_argument('--public-ip', type=ipaddress.IPv4Address)
    args = parser.parse_args()
    if args.what == 'setup':
        setup(args.monthly_gb, str(args.public_ip or ''))
    elif args.what == 'tick':
        tick()
    elif args.what == 'status':
        left, limit = tick(), int((HOME / 'limit').read_text())
        print(f'{(limit - max(left, 0)) / GB:.1f} of {limit / GB:.0f} GB sent in the last {DAYS} days.')
    else:
        write(HOME / 'turn.json', json.dumps(sign_in((HOME / 'secret').read_text(), (HOME / 'address').read_text())), 0o600)
        print(f'Written to {HOME / "turn.json"}. It works for 24 hours and 5 GB.')


if __name__ == '__main__':
    main()
