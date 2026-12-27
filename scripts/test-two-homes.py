#!/usr/bin/env python3
"""Two homes on one Linux machine: do a host and a friend reach each other?

    cargo build --manifest-path iroh-helper/Cargo.toml --target-dir target --example two_homes
    sudo python3 scripts/test-two-homes.py --program target/debug/examples/two_homes

Each home is a network of its own with a PC behind a router that shares one
outside address (NAT) and lets in only what belongs to a connection from the
inside. A small "internet" between them holds iroh's relay. Relay's helper uses
the same iroh with the same settings, and voice-sized packets go to the host and
back.

What it catches: a change to iroh or its settings after which friends no longer
get a direct connection, or lose the call where no direct one is possible. What
it does not: real routers, Windows, and iroh's own public relays.

Some cases add a TURN server (coturn), which lends the host an outside address
when the provider lets nothing through between its own customers.

The last ones use our own station (deploy/turn-station) with its real settings and
firewall, behind an address that is not its own, as at Oracle.

Needs root, iproute2, iptables, nftables and coturn. Everything lives in network namespaces with
names that start with "relayhome" and is removed at the end.
"""
from __future__ import annotations
import argparse
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

RELAY = '44.55.66.1'  # iroh does not offer private addresses to the other side
HOMES = {'host': ('44.55.66', 2, '192.168.1'), 'friend': ('44.77.88', 3, '192.168.50')}
STATION = ('44.66.77.7', '10.9.0.2')  # from outside, and what the machine itself knows
PREFIX = 'relayhome-'
DELAY_MS = 10  # each way between a home and the internet
# A proxy of this machine is not reachable from inside the homes.
ENVIRONMENT = {name: value for name, value in os.environ.items() if not name.lower().endswith('_proxy')}


def load_station():
    path = pathlib.Path(__file__).resolve().parent.parent / 'deploy/turn-station/station.py'
    spec = importlib.util.spec_from_file_location('station', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


station = load_station()


def run(*command: str, check=True) -> subprocess.CompletedProcess:
    return subprocess.run(command, check=check, capture_output=True, text=True, env=ENVIRONMENT)


def ip(net: str, *arguments: str) -> None:
    run('ip', '-n', PREFIX + net, *arguments)


def inside(net: str, *command: str) -> list[str]:
    return ['ip', 'netns', 'exec', PREFIX + net, *command]


def take_down() -> None:
    for line in run('ip', 'netns', 'list').stdout.splitlines():
        name = line.split()[0]
        if name.startswith(PREFIX):
            run('ip', 'netns', 'delete', name, check=False)


def slow(net: str, device: str) -> bool:
    """Not every kernel has this queue; without it the paths are just quicker."""
    return run('tc', '-n', PREFIX + net, 'qdisc', 'add', 'dev', device, 'root', 'netem', 'delay', f'{DELAY_MS}ms',
               check=False).returncode == 0


def put_up(answers: str, blocked: str) -> None:
    for net in ('internet', *HOMES, *(f'router-{home}' for home in HOMES)):
        run('ip', 'netns', 'add', PREFIX + net)
        ip(net, 'link', 'set', 'lo', 'up')
    run(*inside('internet', 'sysctl', '-qw', 'net.ipv4.ip_forward=1'))
    for home, (outside, number, private) in HOMES.items():
        router, short = f'router-{home}', home[0]
        run('ip', 'link', 'add', 'wan', 'netns', PREFIX + router, 'type', 'veth', 'peer', 'name', f'to-{short}',
            'netns', PREFIX + 'internet')
        ip('internet', 'addr', 'add', f'{outside}.1/24', 'dev', f'to-{short}')
        ip('internet', 'link', 'set', f'to-{short}', 'up')
        ip(router, 'addr', 'add', f'{outside}.{number}/24', 'dev', 'wan')
        ip(router, 'link', 'set', 'wan', 'up')
        ip(router, 'route', 'add', 'default', 'via', f'{outside}.1')
        run('ip', 'link', 'add', 'lan', 'netns', PREFIX + router, 'type', 'veth', 'peer', 'name', 'eth0',
            'netns', PREFIX + home)
        ip(router, 'addr', 'add', f'{private}.1/24', 'dev', 'lan')
        ip(router, 'link', 'set', 'lan', 'up')
        ip(home, 'addr', 'add', f'{private}.10/24', 'dev', 'eth0')
        ip(home, 'link', 'set', 'eth0', 'up')
        ip(home, 'route', 'add', 'default', 'via', f'{private}.1')
        slow('internet', f'to-{short}')
        slow(router, 'wan')
        rules = [
            '-t nat -A POSTROUTING -o wan -j MASQUERADE',
            '-A FORWARD -i wan -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT',
            '-A FORWARD -i wan -j DROP',
            '-A INPUT -i wan -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT',
        ]
        if blocked == 'udp' or blocked == f'{home}-udp':
            rules.insert(0, '-A FORWARD -i lan -p udp -j DROP')
        if answers != home:  # one that "answers" tells strangers that nobody is there
            rules.append('-A INPUT -i wan -j DROP')
        run(*inside(router, 'sysctl', '-qw', 'net.ipv4.ip_forward=1'))
        for rule in rules:
            run(*inside(router, 'iptables', *rule.split()))
    if blocked == 'between':
        run(*inside('internet', 'iptables', '-A', 'FORWARD', '-j', 'DROP'))


def put_up_station(may_send: int) -> None:
    outside, private = STATION
    run('ip', 'netns', 'add', PREFIX + 'station')
    run('ip', 'link', 'add', 'ens3', 'netns', PREFIX + 'station', 'type', 'veth', 'peer', 'name', 'to-s', 'netns', PREFIX + 'internet')
    ip('internet', 'addr', 'add', '10.9.0.1/24', 'dev', 'to-s')
    ip('internet', 'link', 'set', 'to-s', 'up')
    ip('station', 'link', 'set', 'lo', 'up')
    ip('station', 'addr', 'add', f'{private}/24', 'dev', 'ens3')
    ip('station', 'link', 'set', 'ens3', 'up')
    ip('station', 'route', 'add', 'default', 'via', '10.9.0.1')
    slow('internet', 'to-s')
    slow('station', 'ens3')
    for rule in (f'-t nat -A PREROUTING -d {outside} -j DNAT --to-destination {private}',
                 f'-t nat -A POSTROUTING -s {private} -j SNAT --to-source {outside}',
                 '-I FORWARD -i to-s -j ACCEPT', '-I FORWARD -o to-s -j ACCEPT'):
        run(*inside('internet', 'iptables', *rule.split()))
    subprocess.run(inside('station', 'nft', '-f', '-'), input=station.rules(may_send), text=True, check=True, env=ENVIRONMENT)


def wait_ready(child: subprocess.Popen, log: pathlib.Path, name: str) -> None:
    until = time.monotonic() + 20
    while 'ready' not in log.read_text():
        if child.poll() is not None or time.monotonic() > until:
            raise RuntimeError(f'the {name} did not start: {log.read_text()[-600:]}')
        time.sleep(.05)


def try_once(program: pathlib.Path, seconds: int, rate: int | None, turn: bool, most: int | None,
             own: bool, off_after: float | None, change: bool) -> dict:
    with tempfile.TemporaryDirectory() as folder:
        children = []
        try:
            sign_in, server = {}, f'{RELAY}:3478'
            if own:
                (pathlib.Path(folder) / 'turn.conf').write_text(station.config('test-secret', *STATION))
                told = station.sign_in('test-secret', f'{STATION[0]}:{station.PORT}')
                sign_in, server = {'TURN_USERNAME': told['username'], 'TURN_PASSWORD': told['password']}, told['address']
                children.append(subprocess.Popen(inside(
                    'station', 'turnserver', '-c', f'{folder}/turn.conf', '--pidfile', f'{folder}/turn.pid', '--userdb', f'{folder}/turndb'),
                    stdout=open(f'{folder}/turn.log', 'w'), stderr=subprocess.STDOUT, env=ENVIRONMENT))
            for number in range(0 if own or not turn else 2 if change else 1):
                children.append(subprocess.Popen(inside(
                    'internet', 'turnserver', '-n', '--listening-port', str(3478 + 2 * number), '--listening-ip', RELAY, '--relay-ip', RELAY, '--lt-cred-mech', '--user', 'relay:homes',
                    '--realm', 'two-homes', '--no-cli', '--no-tls', '--no-dtls', '--log-file', 'stdout', '--simple-log',
                    '--pidfile', f'{folder}/turn{number}.pid', '--userdb', f'{folder}/turndb{number}'),
                    stdout=open(f'{folder}/turn{number}.log', 'w'), stderr=subprocess.STDOUT, env=ENVIRONMENT))
            if change:
                sign_in['TURN_NEXT'] = f'{RELAY}:3480 3'
            for net, role, more in (('internet', 'relay', [str(rate)] if rate else []),
                                    ('host', 'host', [server, *([str(most)] if most else [])] if turn else [])):
                log = pathlib.Path(folder) / f'{role}.log'
                with open(log, 'w') as out:
                    children.append(subprocess.Popen(inside(net, str(program), role, RELAY, *more), stdout=out, stderr=out,
                                                     env={**ENVIRONMENT, **sign_in}))
                wait_ready(children[-1], log, role)
            friend = subprocess.Popen(inside('friend', str(program), 'friend', RELAY, str(seconds)), stdout=subprocess.PIPE,
                                      stderr=subprocess.PIPE, text=True, env=ENVIRONMENT)
            children.append(friend)
            if off_after:
                time.sleep(off_after)
                ip('internet', 'link', 'set', 'to-s', 'down')
            out, errors = friend.communicate(timeout=seconds + 30)
            if friend.returncode:
                raise RuntimeError(f'the friend stopped: {errors[-600:]}')
            result = json.loads(out.splitlines()[-1])
            result['changed'] = 'changed' in (pathlib.Path(folder) / 'host.log').read_text()
            return result
        finally:
            for child in reversed(children):
                child.kill()
                child.wait()


# Name, whose router answers strangers, what is blocked, bytes a second through
# the relay, and the way the voice must take: 'turn' is through a TURN server.
CASES = (
    ('two ordinary routers', '', '', None, 'direct'),
    ("the friend's router answers strangers", 'friend', '', None, 'direct'),
    # Stays on the relay today. A change that makes it direct is welcome.
    ("the host's router answers strangers", 'host', '', None, 'either'),
    ('one provider that lets nothing through between its customers', '', 'between', 60_000, 'relay'),
    ('the same provider, and a TURN server lends the host an address', '', 'between', 60_000, 'turn'),
    # The pictures use up what the TURN server may carry; the call must go on.
    ('the same provider, and the TURN server may carry 5 MB', '', 'between', 60_000, 'spent'),
    ('the same provider, and the host changes to another TURN server', '', 'between', 60_000, 'changed'),
    ('a TURN server, and the friend has no UDP', '', 'friend-udp', 60_000, 'relay'),
    ('no UDP out of either home', '', 'udp', 60_000, 'relay'),
    ('our own station, and a TURN sign-in as the Friends service makes it', '', 'between', 60_000, 'own'),
    ('our own station has sent its month of TURN traffic', '', 'between', 60_000, 'own-spent'),
    ('our own station is switched off during a TURN call', '', 'between', 60_000, 'own-gone'),
)


def judge(result: dict, expected: str) -> str | None:
    if result['came_back'] < 0.8 * result['sent']:
        return 'too much of the voice was lost'
    if expected == 'direct' and result['direct_s'] is None:
        return 'there was no direct connection'
    if expected == 'changed' and (not result['changed'] or result['longest_silence_s'] > 3):
        return 'the call did not change over in time'
    if expected in ('turn', 'own', 'changed'):
        if result['direct_s'] is None:
            return 'the way through the TURN server was not found'
        if (result['pictures_kbit'] or 0) < 5_000:
            return 'pictures are as slow as through the relay'
    if expected == 'spent':
        if result['direct_s'] is None:
            return 'the way through the TURN server was not found'
        if not result['ends_on_relay'] or result['pictures_pause_s'] > 3:
            return 'the call did not go back to the relay in time'
    if expected in ('own-spent', 'own-gone'):
        if result['direct_s'] is None:
            return 'the way through the station was not found'
        if not result['ends_on_relay'] or max(result['longest_silence_s'], result['pictures_pause_s']) > 5:
            return 'the call did not go back to the relay in time'
    if expected == 'relay' and result['direct_s'] is not None:
        return 'these homes cannot have a direct connection; the test itself is wrong'
    shown = {'own': 'turn', 'changed': 'turn', 'own-gone': 'relay'}.get(expected, expected)
    if shown in ('direct', 'turn', 'relay') and result['shown'] != shown:
        return f'Relay would show "{result["shown"]}"'
    # Direct is 4 times the delay of one line; through the relay it is 8 times.
    if result['round_trip_ms'] is None or result['round_trip_ms'] > 250:
        return 'the voice came late'
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--program', type=pathlib.Path, required=True)
    parser.add_argument('--only', default='', help='only the cases with this in their name')
    parser.add_argument('--seconds', type=int, default=5)
    args = parser.parse_args()
    if os.geteuid():
        parser.error('run it with sudo: it makes networks')
    take_down()
    run('ip', 'netns', 'add', PREFIX + 'try')
    if not slow('try', 'lo'):
        print('This kernel cannot delay packets (sch_netem), so the lines are quicker than real ones.')
    failed = 0
    for name, answers, blocked, rate, expected in CASES:
        if args.only not in name:
            continue
        try:
            own = expected.startswith('own')
            for attempt in (1, 2):
                take_down()
                put_up(answers, blocked)
                if own:
                    # Little enough that the pictures use it up with seconds left to see the call go on.
                    put_up_station(1_500_000 if expected == 'own-spent' else 10**12)
                result = try_once(args.program.resolve(), 14 if 'TURN' in name else args.seconds, rate, 'TURN' in name,
                                  5_000_000 if expected == 'spent' else None, own,
                                  9 if expected == 'own-gone' else None, expected == 'changed')
                problem = judge(result, expected)
                if problem is None:
                    break
                print(f'      {name}, try {attempt}: {problem} {result}')
        finally:
            take_down()
        failed += problem is not None
        way = f'direct after {result["direct_s"]:.1f} s' if result['direct_s'] is not None else 'through the relay'
        trip = result['round_trip_ms']
        print(f'{"FAIL" if problem else "ok  "}  {name}: {way}, {result["came_back"]} of {result["sent"]} packets back, '
              f'{trip:.0f} ms there and back, pictures {result["pictures_kbit"] or 0:.0f} kbit/s' if trip is not None else f'FAIL  {name}: nothing came back', flush=True)
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
