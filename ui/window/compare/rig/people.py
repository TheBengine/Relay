# Several people at once, each in a window of their own: python3 people.py <pc>=<web folder> ...
#   python3 people.py noor=$RW_HOME/web mira=dist/window jonas=dist/window noor2=dist/window
# <pc> is also the name of who signs in there; a digit at the end is another PC of the same person.
# Friends service PORT (53300), a window for each on PORT+1..., control on PORT+20:
#   /visit?pc=noor    the account page Relay opened there, signed in as that person
#   /off?pc= /on?pc=  that PC's Relay stops and starts again (its window loses it)
#   /know             everybody becomes everybody's friend
#   /call?as=noor&m=POST&p=/api/...&b={json}   the service asked directly   /people   ids
# Nobody knows anybody at the start. Needs relay-server and relay-web of main in $RIG_BIN (rig/README.md).
import sys; sys.dont_write_bytecode = True
import http.server, importlib.util, json, os, pathlib, re, shutil, signal, subprocess, time, urllib.parse
HERE = pathlib.Path(__file__).resolve().parent; TOOLS = HERE.parents[3]/'scripts'
sys.path.insert(0, str(TOOLS))
spec = importlib.util.spec_from_file_location('acc', TOOLS/'test-accounts-and-servers.py')
A = importlib.util.module_from_spec(spec); spec.loader.exec_module(A)
PORT = int(os.environ.get('PEOPLE_PORT', '53300')); R = HERE/f'run-people-{PORT}'; shutil.rmtree(R, ignore_errors=True); R.mkdir()
B = os.environ['RIG_BIN'] + '/'; F = f'http://127.0.0.1:{PORT}'
procs = {}
def bg(name, args, env=None):
    procs[name] = subprocess.Popen(args, stdout=open(R/(name+'.log'), 'a'), stderr=subprocess.STDOUT, env={**os.environ, **(env or {})}, start_new_session=True)
def stop(*_):
    for p in procs.values(): p.terminate()
    os._exit(0)
signal.signal(signal.SIGTERM, stop); signal.signal(signal.SIGINT, stop)
service = A.AccountService(str(R))
def serve():
    bg('friends', [B+'relay-server', '--bind', '127.0.0.1', '--port', str(PORT), '--udp-port', '0', '--data', str(R/'friends'), '--name', 'Friends', '--people'],
       {'RELAY_ACCOUNT_ISSUER': service.issuer, 'RELAY_ACCOUNT_COMMUNITY_URL': F})
serve(); friends = A.Server(PORT); friends.port = PORT; friends.wait()
pcs = dict(a.split('=', 1) for a in sys.argv[1:]); who = lambda pc: re.sub(r'\d+$', '', pc); tok, ids, read = {}, {}, {}
for n in dict.fromkeys(map(who, pcs)):
    asked = friends.call('POST', '/api/account-login/challenge', payload={'destination': F, 'register': True})
    v = friends.call('POST', '/api/account-login', payload={'challenge_id': asked['challenge_id'], 'id_token': service.identity(asked['nonce'], 'account-of-'+n, n)})
    tok[n], ids[n] = v['token'], v['user']['id']
def on(pc):
    d = R/('pc-'+pc); d.mkdir(exist_ok=True); p = lambda x: str(d/x)
    bg(pc, [B+'relay-web', '--client', os.path.abspath(pcs[pc]), '--loopback', str(PORT+1+list(pcs).index(pc))],
       {'HOME': str(d), 'RELAY_CONFIG_DIR': p('config'), 'RELAY_CRYPTO_DIR': p('crypto'), 'RELAY_PROFILE_DIR': p('profile'), 'RELAY_DEV_VAULT': p('vault'),
        'RELAY_DEV_BROWSER': p('opened'), 'RELAY_ACCOUNT_ISSUER': service.issuer, 'RELAY_PEOPLE_URL': F})
for pc in pcs: on(pc)
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        u = urllib.parse.urlsplit(self.path); q = dict(urllib.parse.parse_qsl(u.query)); pc = q.get('pc'); out = 'ok'
        try:
            if u.path == '/visit':
                f = R/('pc-'+pc)/'opened'
                for _ in range(150):
                    lines = f.read_text().splitlines() if f.exists() else []
                    if len(lines) > read.get(pc, 0): break
                    time.sleep(.1)
                address = lines[read.get(pc, 0)]; read[pc] = read.get(pc, 0) + 1; service.visit(address, who(pc))
            elif u.path == '/off': procs[pc].terminate(); procs[pc].wait()
            elif u.path == '/on': serve() if pc == 'friends' else on(pc)
            elif u.path == '/call': out = json.dumps(friends.call(q['m'], q['p'], tok[q['as']], json.loads(q['b']) if 'b' in q else None))
            elif u.path == '/know': # everybody is everybody's friend
                for a in ids:
                    for b in ids:
                        if a < b:
                            friends.call('POST', '/api/people/requests', tok[a], {'handle': b}); friends.call('POST', '/api/friends/' + ids[a], tok[b])
            elif u.path == '/people': out = json.dumps(ids)
        except Exception as e: out = 'ERROR ' + repr(e)
        b = out.encode(); self.send_response(200); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
print('ready', flush=True)
http.server.ThreadingHTTPServer(('127.0.0.1', PORT+20), H).serve_forever()
