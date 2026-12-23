# a second window of Alex on its own port, so two runs can go side by side: python3 web3.py <web> <port>
import os,subprocess,pathlib,sys
R=pathlib.Path('/tmp/rw/inventory/rig/run'); d=R/('Alex'+sys.argv[2]); d.mkdir()
env={**os.environ,'DISPLAY':':99','HOME':str(d),'RELAY_CONFIG_DIR':str(d/'cfg'),'RELAY_CRYPTO_DIR':str(d/'crypto'),'RELAY_TEST_SERVER':'http://127.0.0.1:53100','RELAY_TEST_USERNAME':'Alex','RELAY_TEST_PASSWORD':'Proof-Password-2026!'}
p=subprocess.Popen(['/tmp/rt/debug/relay-web','--client',sys.argv[1],'--loopback',sys.argv[2]],stdout=open(R/(d.name+'.log'),'w'),stderr=subprocess.STDOUT,env=env,start_new_session=True); open(R/'pids','a').write(f'{p.pid}\n')
