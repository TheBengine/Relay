import json, subprocess, sys, time, urllib.request, urllib.error, uuid, pathlib, os, shutil
H=pathlib.Path(__file__).resolve().parent; W=os.environ.get('RW_HOME','/tmp/rw/kit'); B=os.environ.get('RIG_BIN',W+'/bin')+'/'; PW='Proof-Password-2026!'
P0=int(os.environ.get('RIG_PORT','53100')); R=pathlib.Path(os.environ.get('RIG_DIR') or H/'run'); shutil.rmtree(R,ignore_errors=True); R.mkdir(parents=True)
port=P0; base=f'http://127.0.0.1:{port}'
import socket
for q in (P0,P0+1,P0+2):
    k=socket.socket(); k.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1); k.bind(('127.0.0.1',q)); k.close()
def bg(args,log,env=None):
    p=subprocess.Popen(args,stdout=open(R/log,'w'),stderr=subprocess.STDOUT,env=env,start_new_session=True)
    open(R/'pids','a').write(f'{p.pid}\n'); return p
bg([B+'relay-server','--bind','127.0.0.1','--port',str(port),'--udp-port','0','--data',str(R/'data'),'--name','The Commons'],'server.log')
def call(m,path,token=None,payload=None,ok=False):
    req=urllib.request.Request(base+path,method=m,data=None if payload is None else json.dumps(payload).encode(),headers={'Content-Type':'application/json',**({'Authorization':'Bearer '+token} if token else {})})
    for a in range(14):
        try:
            with urllib.request.urlopen(req,timeout=10) as r:
                b=r.read(); return json.loads(b) if b else None
        except urllib.error.HTTPError as e:
            t=e.read()[:300]
            if e.code==429: time.sleep(1.5); continue
            if ok: print('!',m,path,e.code,t); return None
            raise AssertionError(f'{m} {path}: {e.code} {t}')
for _ in range(100):
    try: call('GET','/health'); break
    except (OSError,AssertionError): time.sleep(.1)
us=[]
for n in ('Alex','Mira','Jonas'):
    b={'username':n,'password':PW}
    if us: b['invite']=call('POST','/api/invites',us[0]['token'])['code']
    us.append(call('POST','/api/register',payload=b))
t=[u['token'] for u in us]; a=t[0]
boot=call('GET','/api/bootstrap',a)
json.dump(boot,open(R/'boot.json','w'),indent=1)
print(json.dumps({k:(v if not isinstance(v,(list,dict)) else type(v).__name__) for k,v in boot.items()})[:1500])
prot=boot.get('protection') or {}
print('protection',prot)
if not os.environ.get('SEED_PROTECTED'): call('PUT','/api/protection',a,{'level':'open','expected_revision':prot.get('revision',0)},ok=True)
print(call('PUT','/api/settings/chat-features',a,{'link_previews':False},ok=True))
g=next(c['id'] for c in boot['channels'] if c['name']=='general')
call('POST','/api/channels',a,{'name':'planning','kind':'text','topic':'Plans for our next game night'})
call('POST','/api/conversations',a,{'name':'ideas','kind':'forum'},ok=True)
call('POST','/api/conversations',a,{'name':'news','kind':'announcement'},ok=True)
for w,x in [(0,'Welcome to The Commons. This is our little place to hang out.'),(1,'Game night at eight? I have a couple of maps we could try.'),(2,'I am in. I will jump into the Lounge when I get home.'),(0,'Sounds good. Text channels and **voice rooms** are ready. https://example.com'),(1,'I like having the server on our own PC. @Alex')]:
    call('POST','/api/messages',t[w],{'content':x,'client_id':uuid.uuid4().hex,'channel_id':g},ok=True)
ids=[u['user']['id'] for u in us]
call('POST','/api/friends/'+ids[1],t[0],ok=True); call('POST','/api/friends/'+ids[0],t[1],ok=True); call('POST','/api/friends/'+ids[0],t[2],ok=True)
exec(open(H/'seed_more.py').read())
json.dump({'tokens':t,'users':ids,'channels':ch,'general':ch['general'],'base':base,'pw':PW},open(R/'state.json','w'))
client=sys.argv[1] if len(sys.argv)>1 else W+'/web'
for i,(n,p) in enumerate((('Alex',P0+1),('Mira',P0+2))):
    d=R/n; d.mkdir()
    env={**os.environ,'DISPLAY':':99','HOME':str(d),'RELAY_CONFIG_DIR':str(d/'cfg'),'RELAY_CRYPTO_DIR':str(d/'crypto'),'RELAY_TEST_SERVER':base,'RELAY_TEST_USERNAME':n,'RELAY_TEST_PASSWORD':PW,**({'RELAY_DEV_VAULT':str(d/'vault')} if os.environ.get('RIG_VAULT') else {})} # RIG_VAULT: can write encrypted messages
    bg([B+'relay-web','--client',client if n=='Alex' else os.environ.get('RIG_MIRA',W+'/web'), # Mira only acts for others: the present window, unless asked otherwise
        '--loopback',str(p)],n+'.log',env)
print('ok')
