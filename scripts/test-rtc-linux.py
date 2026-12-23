#!/usr/bin/env python3
"""Run the native SDK opt-ins on Linux against an owned local Relay and SFU.

The Linux counterpart of test-rtc.py: the same fixture and tests, without the
Windows launcher. It starts its own relay-server and livekit-server on unused
loopback ports, makes throwaway accounts, and stops both at the end.
"""
from __future__ import annotations
import argparse, importlib.util, json, os, pathlib, secrets, socket, subprocess, tempfile, time, urllib.request

package = pathlib.Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--server', type=pathlib.Path, required=True)
parser.add_argument('--sfu', type=pathlib.Path, required=True)
parser.add_argument('--test-binary', type=pathlib.Path, required=True)
parser.add_argument('--timeout', type=int, default=90)
parser.add_argument('--viewers-take', type=int, metavar='KBIT',
                    help='slow the way from the SFU to viewers down to this; needs root and a network of its own (unshare -n)')
parser.add_argument('--friend-behind-relay', type=pathlib.Path, metavar='PROGRAM',
                    help='example slow_home of iroh-helper: a friend gets no more than --viewers-take through relay-iroh and an '
                         'iroh relay, voice included; needs root and a network of its own (unshare -n)')
parser.add_argument('tests', nargs='+', help='names of ignored tests to run, in order')
args = parser.parse_args()
if args.friend_behind_relay and not args.viewers_take:
    parser.error('--friend-behind-relay needs --viewers-take')

spec = importlib.util.spec_from_file_location('relay_integration', package/'scripts/test-integration.py')
helpers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helpers)
ports: list[int] = []
while len(ports) < 6:
    kind = socket.SOCK_DGRAM if len(ports) in (1, 4) else socket.SOCK_STREAM
    value = helpers.unused_port(kind)
    if value not in ports:
        ports.append(value)
port, udp, sfu_port, sfu_tcp, sfu_udp, peer = ports

work = pathlib.Path(tempfile.mkdtemp(prefix='relay-rtc-'))
data = work/'data'
data.mkdir()
key, secret = 'relay-test', secrets.token_hex(32)
config = work/'livekit.yaml'
# Behind a relay the SFU says it is at 127.0.0.9, where slow_home listens.
address = 'node_ip: 127.0.0.9\n  use_ice_lite: true\n  ips: {includes: ["127.0.0.1/32"]}' if args.friend_behind_relay else 'node_ip: 127.0.0.1'
config.write_text(f'''port: {sfu_port}
bind_addresses: ["127.0.0.1"]
rtc:
  tcp_port: {0 if args.friend_behind_relay else sfu_tcp}
  udp_port: {sfu_udp}
  use_external_ip: false
  enable_loopback_candidate: true
  {address}
keys:
  {key}: "{secret}"
logging:
  level: info
''', encoding='utf-8')
config.chmod(0o600)
env = os.environ | {
    'RELAY_RTC_URL': f'ws://127.0.0.1:{port}', 'RELAY_RTC_API_URL': f'http://127.0.0.1:{sfu_port}',
    'RELAY_RTC_API_KEY': key, 'RELAY_RTC_API_SECRET': secret,
}
children = []


def start(name: str, command: list[str], url: str, **options) -> None:
    log = open(work/f'{name}.log', 'w', encoding='utf-8')
    child = subprocess.Popen(command, stdout=log, stderr=log, **options)
    children.append(child)
    until = time.monotonic()+20
    while True:
        assert child.poll() is None, f'{name} exited; see {log.name}'
        try:
            urllib.request.urlopen(url, timeout=1).close()
            return
        except OSError:
            assert time.monotonic() < until, f'{name} did not answer; see {log.name}'
            time.sleep(.1)


def own_network() -> None:
    routes = subprocess.run(['ip', 'route'], check=True, capture_output=True, text=True).stdout
    assert not routes, 'run this under "unshare -n"; it changes the network'
    for command in (
        'ip link set lo up',
        # WebRTC looks for more than a loopback device.
        'ip link add relaytest type veth peer name relaypeer',
        'ip link set relaypeer up',
        'ip addr add 10.77.0.1/24 dev relaytest',
        'ip link set relaytest up',
        'ip route add default dev relaytest',
    ):
        subprocess.run(command.split(), check=True)


def slow_down(kbit: int) -> None:
    """Large packets from the SFU go through a slow line that holds half a second."""
    for command in (
        'tc qdisc add dev lo root handle 1: htb default 1 r2q 1000',
        'tc class add dev lo parent 1: classid 1:1 htb rate 10gbit',
        f'tc class add dev lo parent 1: classid 1:2 htb rate {kbit}kbit burst 5k',
        f'tc qdisc add dev lo parent 1:2 bfifo limit {kbit * 1000 // 8 // 2}',
        # Small ones are the SFU's answers to the one who shares.
        f'tc filter add dev lo parent 1: protocol ip prio 1 u32 match ip sport {sfu_udp} 0xffff match u16 0x0000 0xfe00 at 2 flowid 1:1',
        f'tc filter add dev lo parent 1: protocol ip prio 2 u32 match ip sport {sfu_udp} 0xffff flowid 1:2',
    ):
        subprocess.run(command.split(), check=True)


failed = []
try:
    if args.viewers_take:
        own_network()
        if not args.friend_behind_relay:
            slow_down(args.viewers_take)
    start('sfu', [str(args.sfu.resolve()), '--config', str(config)], f'http://127.0.0.1:{sfu_port}/')
    server = [str(args.server.resolve()), '--bind', '127.0.0.1', '--port', str(port), '--udp-port', str(udp),
              '--data', str(data), '--name', 'RTC fixture']
    start('server', server, f'http://127.0.0.1:{port}/health', env=env)
    api = helpers.API(port)
    users: dict[str, dict] = {}
    for name in ('alice', 'bob', 'eve'):
        body = {'username': name, 'password': 'private-rtc-fixture-password'}
        if users:
            body['invite'] = api.call('POST', '/api/invites', users['alice']['session']['token'])['code']
        users[name] = {'session': api.call('POST', '/api/register', payload=body)}
    admin = users['alice']['session']['token']
    room = next(c['id'] for c in api.call('GET', '/api/bootstrap', admin)['channels'] if c['kind'] == 'voice')
    other = api.call('POST', '/api/channels', admin, {'name': 'isolated', 'kind': 'voice'})['id']
    tickets = work/'private-tickets.json'
    tickets.write_text(json.dumps({'base': api.base, 'room_id': room, 'other_id': other, 'users': users}), encoding='utf-8')
    tickets.chmod(0o600)
    if args.friend_behind_relay:
        # The friends' entrance opens only once there is an administrator.
        first = children.pop()
        first.terminate()
        first.wait(10)
        start('server', [*server, '--network-peer-port', str(peer)], f'http://127.0.0.1:{port}/health', env=env)
        ingress = json.loads((data/'server-runtime.json').read_text(encoding='utf-8'))['network_ingress_token']
        home_log = work/'slow-home.log'
        with open(home_log, 'w', encoding='utf-8') as log:
            children.append(subprocess.Popen([str(args.friend_behind_relay.resolve())], stdout=log, stderr=log, env=os.environ | {
                'LIMIT': str(args.viewers_take*125), 'SFU_PORT': str(sfu_udp), 'PEER_PORT': str(peer), 'INGRESS': ingress,
                'SLOW_NOW': str(work/'slow-now'), 'ROUTE': str(work/'route')}))
        until = time.monotonic()+20
        while 'READY' not in home_log.read_text(encoding='utf-8'):
            assert children[-1].poll() is None and time.monotonic() < until, home_log.read_text(encoding='utf-8')
            time.sleep(.1)
    test_env = os.environ | {'RELAY_TEST_SLOW_NOW': str(work/'slow-now'), 'RELAY_TEST_ROUTE': str(work/'route'),
                             'RELAY_RTC_TEST_TICKETS': str(tickets), 'RELAY_TEST_WORK_ROOT': str(work/'scratch')}
    for test in args.tests:
        started = time.monotonic()
        try:
            result = subprocess.run([str(args.test_binary.resolve()), test, '--ignored', '--nocapture', '--test-threads=1'],
                                    cwd=package, env=test_env, timeout=args.timeout, capture_output=True, text=True)
            output, passed = result.stdout+result.stderr, result.returncode == 0 and '1 passed' in result.stdout
        except subprocess.TimeoutExpired as error:
            output, passed = f'{error.stdout}\n{error.stderr}\ntimed out', False
        (work/f'{test}.log').write_text(output, encoding='utf-8')
        print(f'{"PASS" if passed else "FAIL"} {test} {time.monotonic()-started:.1f}s')
        print('\n'.join(line[line.index('measure '):] for line in output.splitlines() if 'measure ' in line))
        if not passed:
            failed.append(test)
            print('\n'.join(output.splitlines()[-25:]))
finally:
    for child in reversed(children):
        child.terminate()
        try:
            child.wait(10)
        except subprocess.TimeoutExpired:
            child.kill()
if args.friend_behind_relay and (work/'slow-home.log').exists():
    print((work/'slow-home.log').read_text(encoding='utf-8')[-3000:])
print('Logs:', work)
raise SystemExit(bool(failed))
