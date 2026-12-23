# make.py: a community with a channel "history" of 4000 messages, kept in /tmp/motion for go.py
import json,os,subprocess,sqlite3,time,uuid,random,urllib.request,io,shutil,datetime
from PIL import Image,ImageDraw
W=os.path.abspath(os.path.dirname(__file__)+'/../rig')+'/'; D=W+'run-53700'
env={**os.environ,'RIG_PORT':'53700','RIG_DIR':D}
subprocess.run([W+'up.sh','/tmp/rw/kit/web'],env=env,check=True)
s=json.load(open(D+'/state.json')); 
def call(m,p,b=None,t=0):
    r=urllib.request.Request(s['base']+p,method=m,data=None if b is None else json.dumps(b).encode(),headers={'Content-Type':'application/json','Authorization':'Bearer '+s['tokens'][t]})
    x=urllib.request.urlopen(r).read(); return json.loads(x) if x else None
call('POST','/api/channels',{'name':'history','kind':'text','topic':'Thousands of messages'})
f=call('GET','/api/bootstrap'); ch={c['name']:c['id'] for c in f['channels']}; s['channels']=ch
time.sleep(1); subprocess.run([W+'stop.sh'],env=env,check=True); time.sleep(1.5)
json.dump(s,open(D+'/state.json','w'))
d=sqlite3.connect(D+'/data/relay.sqlite3'); R=random.Random(7); N=4000; h=ch['history']; us=s['users']
def png(w,hh,c):
    i=Image.new('RGB',(w,hh),c); q=ImageDraw.Draw(i); q.ellipse((9,9,w-9,hh-9),fill=(255-c[0],c[1],200)); b=io.BytesIO(); i.save(b,'PNG'); return b.getvalue()
W1='the server plan works fine tonight and somebody should check whether our new panel still fits behind the old shelf before we order another one next week'.split()
now=time.time(); ids=[]; seq=d.execute('select max(sequence) from message_changes').fetchone()[0]; seq=max(seq,d.execute('select max(sequence) from message_order').fetchone()[0]); who=0
for n in range(1,N+1):
    if R.random()<.45: who=R.randrange(3)
    at=now-(N-n)*47-600; k=R.random(); mid=str(uuid.UUID(int=R.getrandbits(128),version=4)); x=f'M{n} '+' '.join(R.choices(W1,k=R.choice((2,5,9,20,60))))
    if k<.05: x+='\n```rust\n'+'\n'.join(f'let a{i} = {i};' for i in range(R.randrange(2,14)))+'\n```'
    elif k<.10: x+='\n'+'\n'.join('- '+w for w in R.choices(W1,k=5))
    elif k<.13: x+=' https://example.com/page/'+str(n)
    elif k<.15: x+=' 😀 :party:'
    elif k<.17: x='# '+x
    rep=R.choice(ids[-40:]) if ids and R.random()<.08 else None
    if n in (3990,3985): rep=ids[299 if n==3990 else 1999]
    if n==500: x='@Alex the needle lies here'; 
    if n==1200: x='M1200 pinned zebra words'
    cid=uuid.UUID(int=R.getrandbits(128)).hex; ts=datetime.datetime.fromtimestamp(at,datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.')+'%03dZ'%(at*1000%1000)
    d.execute('insert into messages values(?,?,?,?,?,?,?,?,?,?,?)',(mid,h,None,us[who],x,ts,int(at),None,rep,cid,'0'*64))
    seq+=1; d.execute('insert into message_order values(?,?)',(seq,mid)); d.execute('insert into message_changes values(?,?,?,?,?,?,0)',(seq,'created',mid,h,None,us[who])); d.execute('insert into send_receipts values(?,?,?,?)',(us[who],cid,'0'*64,mid))
    if n==500: d.execute('insert into mentions values(?,?)',(mid,us[0]))
    if n==1200: pin=mid
    if .17<k<.21:
        for j in range(R.choice((1,1,1,3))):
            b=png(R.randrange(200,900),R.randrange(150,900),(R.randrange(256),R.randrange(256),90)); d.execute('insert into uploads values(?,?,?,?,?,?,?,?)',(str(uuid.UUID(int=R.getrandbits(128),version=4)),us[who],mid,f'pic{n}-{j}.png','image/png',len(b),b,int(at)))
    ids.append(mid)
print(d.execute("select sql from sqlite_master where name='channel_pins'").fetchone(),d.execute('select * from channel_pins').fetchall())
print(d.execute('select * from read_states').fetchall())
c=[r[1] for r in d.execute('pragma table_info(channel_pins)')]; old=dict(zip(c,d.execute('select * from channel_pins').fetchone())); old['channel_id']=h; old['message_id']=pin
d.execute(f"insert into channel_pins({','.join(c)}) values({','.join('?'*len(c))})",[old[k] for k in c])
for u in us[:2]: d.execute("insert or replace into read_states values(?,?,?,?)",(u,'channel',h,seq))
d.commit(); d.execute('pragma wal_checkpoint(truncate)'); d.close()
os.makedirs('/tmp/motion',exist_ok=True); json.dump(ids,open('/tmp/motion/ids.json','w')); shutil.rmtree('/tmp/motion/data',ignore_errors=True); shutil.copytree(D+'/data','/tmp/motion/data'); shutil.copy(D+'/state.json','/tmp/motion/state.json')
