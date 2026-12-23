# Rig for signed-out screens and the Friends service: python3 qa.py <web folder>
# friends 53200, community 53201, window 53202 (nobody signed in), control 53211:
#   /visit?name=noor  the account page Relay opened, signed in there as noor (no name: closed again)
#   /invite           a fresh invitation to the community    /dead  one to a server that is gone
import sys; sys.dont_write_bytecode = True
import importlib.util, json, os, pathlib, shutil, signal, subprocess, sys, time, urllib.parse, http.server
HERE = pathlib.Path(__file__).resolve().parent; TOOLS = HERE.parents[3]/'scripts'
sys.path.insert(0, str(TOOLS))
s = importlib.util.spec_from_file_location('acc', TOOLS/'test-accounts-and-servers.py')
A = importlib.util.module_from_spec(s); s.loader.exec_module(A)
R = HERE/'run-account'; shutil.rmtree(R, ignore_errors=True); R.mkdir()
B = os.environ.get('RIG_BIN', os.environ.get('RW_HOME', '/tmp/rw/kit') + '/bin') + '/'
procs = []
def bg(args, log, env=None):
    p = subprocess.Popen(args, stdout=open(R/log, 'w'), stderr=subprocess.STDOUT, env={**os.environ, **(env or {})}, start_new_session=True); procs.append(p)
def stop(*_):
    for p in procs: p.terminate()
    os._exit(0)
signal.signal(signal.SIGTERM, stop); signal.signal(signal.SIGINT, stop)
def server(port, name, title, env=None, *extra):
    bg([B+'relay-server','--bind','127.0.0.1','--port',str(port),'--udp-port','0','--data',str(R/name),'--name',title,*extra], name+'.log', env)
    v = A.Server(port); v.port = port; v.wait(); return v
service = A.AccountService(str(R))
F = 'http://127.0.0.1:53200'
friends = server(53200, 'friends', 'Friends', {'RELAY_ACCOUNT_ISSUER': service.issuer, 'RELAY_ACCOUNT_COMMUNITY_URL': F}, '--people')
people = {}
for n in ('mira', 'jonas', 'noor'):
    asked = friends.call('POST', '/api/account-login/challenge', payload={'destination': F, 'register': True})
    people[n] = friends.call('POST', '/api/account-login', payload={'challenge_id': asked['challenge_id'], 'id_token': service.identity(asked['nonce'], 'account-of-'+n, n)})
tok = {n: v['token'] for n, v in people.items()}; ids = {n: v['user']['id'] for n, v in people.items()}
def t(what, *a, **k):
    try: return friends.call(*a, **k)
    except BaseException as e: print('!', what, e)
for n in ('mira', 'jonas'):
    t('ask', 'POST', '/api/people/requests', tok[n], {'handle': 'noor'}); t('yes', 'POST', '/api/friends/'+ids[n], tok['noor'])
g = t('group', 'POST', '/api/conversations', tok['noor'], {'name': 'Weekend crew', 'kind': 'group', 'member_ids': [ids['mira'], ids['jonas']]}); print('group', json.dumps(g)[:600])
print('invited', str(t('group2', 'POST', '/api/conversations', tok['mira'], {'name': 'Book club', 'kind': 'group', 'member_ids': [ids['noor']]}))[:600])
for n in ('mira', 'jonas'):
    boot = t('boot', 'GET', '/api/bootstrap', tok[n]); inv = [i for i in (boot.get('group_invitations') or []) ]; print(n, str(inv)[:200])
    for i in inv: t('accept', 'POST', '/api/group-invitations/'+i['channel_id']+'/accept', tok[n])
home = server(53201, 'home', 'The Commons'); home.seed()
env = {'HOME': str(R/'pc'), 'RELAY_CONFIG_DIR': str(R/'pc/config'), 'RELAY_CRYPTO_DIR': str(R/'pc/crypto'), 'RELAY_PROFILE_DIR': str(R/'pc/profile'), 'RELAY_DEV_VAULT': str(R/'pc/vault'),
       'RELAY_DEV_BROWSER': str(R/'pc/opened'), 'RELAY_ACCOUNT_ISSUER': service.issuer, 'RELAY_PEOPLE_URL': F}
(R/'pc').mkdir()
bg([B+'relay-web','--client',os.path.abspath(sys.argv[1]),'--loopback','53202'], 'web.log', env)
class H(http.server.BaseHTTPRequestHandler):
    read = 0
    def log_message(self, *_): pass
    def do_GET(self):
        u = urllib.parse.urlsplit(self.path); q = dict(urllib.parse.parse_qsl(u.query)); out = ''
        try:
            if u.path == '/visit':
                for _ in range(150):
                    lines = (R/'pc/opened').read_text().splitlines() if (R/'pc/opened').exists() else []
                    if len(lines) > H.read: break
                    time.sleep(.1)
                address = lines[H.read]; H.read += 1; out = json.dumps(service.visit(address, q.get('name')))
            elif u.path == '/invite': out = home.link()
            elif u.path == '/dead': out = A.iroh.invitation('http://127.0.0.1:53299', home.id, 'code')
            elif u.path == '/people': out = json.dumps({'tokens': tok, 'ids': ids, 'group': g})
        except Exception as e: out = 'ERROR ' + repr(e)
        b = out.encode(); self.send_response(200); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
print('ready', flush=True)
http.server.ThreadingHTTPServer(('127.0.0.1', 53211), H).serve_forever()
