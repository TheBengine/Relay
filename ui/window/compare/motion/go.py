# go.py <port> <client folder>: the made community, fresh, on that port
import sys,os,shutil,subprocess,json,time,urllib.request
W=os.path.abspath(os.path.dirname(__file__)+'/../rig')+'/'
P=int(sys.argv[1]); client=sys.argv[2]; R=f'{W}run-{P}'; B='/tmp/rw/kit/bin/'
if os.path.exists(R+'/pids'): subprocess.run([W+'stop.sh'],env={**os.environ,'RIG_DIR':R}); time.sleep(1)
shutil.rmtree(R,ignore_errors=True); shutil.copytree('/tmp/motion/data',R+'/data')
def bg(a,log,env=None):
    p=subprocess.Popen(a,stdout=open(f'{R}/{log}','w'),stderr=subprocess.STDOUT,env=env,start_new_session=True); open(R+'/pids','a').write(f'{p.pid}\n'); return p.pid
sp=bg([B+'relay-server','--bind','127.0.0.1','--port',str(P),'--udp-port','0','--data',R+'/data','--name','The Commons'],'server.log'); open(R+'/server.pid','w').write(str(sp))
for _ in range(100):
    try: urllib.request.urlopen(f'http://127.0.0.1:{P}/health'); break
    except OSError: time.sleep(.1)
s=json.load(open('/tmp/motion/state.json')); s['base']=f'http://127.0.0.1:{P}'; json.dump(s,open(R+'/state.json','w'))
for n,q in (('Alex',P+1),('Mira',P+2)):
    d=f'{R}/{n}'; os.mkdir(d)
    bg([os.environ.get('WEB',B+'relay-web'),'--client',client if n=='Alex' else '/tmp/rw/kit/web','--loopback',str(q)],n+'.log',{**os.environ,'DISPLAY':':99','HOME':d,'RELAY_CONFIG_DIR':d+'/cfg','RELAY_CRYPTO_DIR':d+'/crypto','RELAY_TEST_SERVER':s['base'],'RELAY_TEST_USERNAME':n,'RELAY_TEST_PASSWORD':s['pw']})
print('up',P)
