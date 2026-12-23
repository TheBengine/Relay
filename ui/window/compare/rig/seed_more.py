# continues seed.py: a community with something in every place. Names and order are fixed.
import base64, io, urllib.parse, wave, math, struct
from PIL import Image, ImageDraw
def png(w,h,c,shape='o',fmt='PNG'):
    i=Image.new('RGBA' if fmt=='PNG' else 'RGB',(w,h),(0,0,0,0) if fmt=='PNG' else c); d=ImageDraw.Draw(i)
    if shape=='o': d.ellipse((4,4,w-4,h-4),fill=c)
    elif shape=='g':
        for x in range(w): d.line((x,0,x,h),fill=(int(255*x/w),c[1],c[2]))
    else: d.rectangle((6,6,w-6,h-6),fill=c)
    b=io.BytesIO(); i.save(b,fmt); return b.getvalue()
def b64(b): return base64.b64encode(b).decode()
def upload(tok,name,mime,data):
    req=urllib.request.Request(base+'/api/uploads?'+urllib.parse.urlencode({'name':name,'mime':mime}),method='POST',data=data,headers={'Content-Type':mime,'Authorization':'Bearer '+tok})
    try:
        with urllib.request.urlopen(req,timeout=10) as r: return json.loads(r.read())['id']
    except urllib.error.HTTPError as e: print('! upload',name,e.code,e.read()[:200])
def say(w,ch,x,**k): return call('POST','/api/messages',t[w],{'content':x,'client_id':uuid.uuid4().hex,'channel_id':ch,**k},ok=True)
ch={c['name']:c['id'] for c in call('GET','/api/bootstrap',a)['channels']}
for n,c in (('party',(240,90,120,255)),('relay_heart',(90,120,240,255)),('gg',(80,200,120,255))): call('PUT','/api/assets/emoji/'+n,a,{'image_base64':b64(png(128,128,c))},ok=True)
for n,c in (('wave',(250,180,60,255)),('nope',(200,60,60,255))): call('PUT','/api/assets/sticker/'+n,a,{'image_base64':b64(png(320,320,c,'r'))},ok=True)
call('PUT','/api/assets/server_icon/community',a,{'image_base64':b64(png(256,256,(60,90,200,255),'r'))},ok=True)
roles=[]
for i,(n,c,p) in enumerate((('Moderator',0xE67E22,0x3ff&~512),('Builder',0x2ECC71,143),('Guest list',0x95A5A6,3))):
    roles.append(call('POST','/api/roles',a,{'name':n,'color':c,'position':3-i,'permissions':p},ok=True))
boot=call('GET','/api/bootstrap',a)
def rid(n): return next((r['id'] for r in boot['roles'] if r['name']==n),None)
call('PUT',f'/api/members/{ids[1]}/roles',a,{'user_id':ids[1],'role_ids':[rid('Moderator')]},ok=True)
call('PUT',f'/api/members/{ids[2]}/roles',a,{'user_id':ids[2],'role_ids':[rid('Builder')]},ok=True)
cat=call('POST','/api/categories',a,{'name':'Projects','position':1},ok=True)
print('category',cat)
cid=(cat or {}).get('id')
for n,k in (('workshop','text'),('Workbench','voice')): call('POST','/api/channels',a,{'name':n,'kind':k,'topic':'','category_id':cid},ok=True)
call('POST','/api/channels',a,{'name':'staff-only','kind':'text','topic':'Only for moderators','visibility':'private','category_id':cid},ok=True)
call('POST','/api/conversations',a,{'name':'Town hall','kind':'stage'},ok=True)
ch={c['name']:c['id'] for c in call('GET','/api/bootstrap',a)['channels']}; print(list(ch))
# long history
for i in range(60): say(i%3,ch['workshop'],f'Build log {i+1}: '+['checked the wiring.','the case fits now.','painted the second panel, it needs another coat before we screw it down.'][i%3])
g=ch['general']
say(1,g,'# Heading\n## Smaller\n- one\n- two\n  - nested\n1. first\n2. second\n> a quote\n\n**bold** *italic* __underline__ ~~gone~~ ||spoiler|| `inline` <t:1766000000:R>\n```rust\nfn main() { println!("hi"); }\n```\n-# small print')
say(0,g,'Custom :party: and unicode 🎉 😀')
r=say(1,g,'Look at this picture',attachment_ids=[x for x in [upload(t[1],'sunset.png','image/png',png(640,400,(30,90,180),'g','PNG'))] if x])
if r: call('POST',f"/api/messages/{r['id']}/reactions",t[0],{'emoji':'👍','active':True},ok=True); call('POST',f"/api/messages/{r['id']}/reactions",t[2],{'emoji':'👍','active':True},ok=True); call('POST',f"/api/messages/{r['id']}/reactions",t[1],{'emoji':'🔥','active':True},ok=True)
say(2,g,'Three pictures',attachment_ids=[x for x in [upload(t[2],f'p{i}.png','image/png',png(300,200+40*i,(30,60*i+40,180),'g')) for i in range(3)] if x])
say(0,g,'Notes and code',attachment_ids=[x for x in [upload(t[0],'notes.txt','text/plain',b'line one\nline two\n'*20),upload(t[0],'data.zip','application/zip',b'PK\x05\x06'+b'\0'*18)] if x])
w=io.BytesIO(); f=wave.open(w,'wb'); f.setparams((1,2,16000,0,'NONE','')); f.writeframes(b''.join(struct.pack('<h',int(8000*math.sin(i*.17))) for i in range(48000))); f.close()
say(1,g,'A sound',attachment_ids=[x for x in [upload(t[1],'tone.wav','audio/wav',w.getvalue())] if x])
q=say(2,g,'Who brings snacks?'); say(0,g,'I do.',reply_to_id=(q or {}).get('id'))
say(1,g,'relay-poll:v1:'+json.dumps({'question':'When do we play?','options':['Friday','Saturday','Sunday'],'multiple':False}))
say(1,g,'@Alex are you there?',mentions=[ids[0]])
if q: call('PUT',f"/api/channels/{g}/pins/{q['id']}",a,ok=True)
if r: call('PUT',f"/api/channels/{g}/pins/{r['id']}",a,ok=True)
th=call('POST','/api/conversations',a,{'name':'Snack planning','kind':'thread','parent_id':g},ok=True); print('thread',th)
if th: say(0,th.get('channel_id') or th.get('id') or th['channel']['id'],'Chips and dip.')
for n,x in (('Build a second table','We need more room.'),('Name for the robot','Any ideas?')):
    p=call('POST','/api/conversations',t[1],{'name':n,'kind':'thread','parent_id':ch['ideas']},ok=True)
    if p: say(1,p.get('channel_id') or p.get('id') or p['channel']['id'],x)
say(0,ch['news'],'The new workshop opens on Saturday.')
def dm(w,to,x): return call('POST','/api/messages',t[w],{'content':x,'client_id':uuid.uuid4().hex,'recipient_id':ids[to]},ok=True)
dm(1,0,'Hi Alex, are you free tonight?'); dm(0,1,'Yes, after eight.'); dm(1,0,'Great!')
call('POST','/api/conversations',a,{'name':'Weekend crew','kind':'group','member_ids':[ids[1]]},ok=True)
# a fourth person who is banned, a fifth who is blocked
for n in ('Troll','Nora'):
    u=call('POST','/api/register',payload={'username':n,'password':PW,'invite':call('POST','/api/invites',a)['code']},ok=True)
    if not u: continue
    ids.append(u['user']['id']); t.append(u['token'])
call('POST','/api/friends/'+ids[4],t[0],ok=True)
call('POST','/api/invites',a,{'max_uses':5,'expires_in':86400,'label':'For the club'},ok=True)
call('POST','/api/webhooks',a,{'channel_id':ch['news'],'name':'Builder bot'},ok=True)
if q: call('POST','/api/reports',t[1],{'reason':'spam','share_evidence':True,'message_id':q['id'],'evidence':'Too many snacks'},ok=True)
# everybody but Troll has a picture: the one Relay picks otherwise follows from the random person id and would differ on every rig
for w,rgb in ((0,(60,150,110)),(1,(220,120,60)),(2,(200,170,40)),(4,(150,80,190))):
    urllib.request.urlopen(urllib.request.Request(base+'/api/profile/avatar',method='PUT',data=png(256,256,(*rgb,255)),headers={'Content-Type':'image/png','Authorization':'Bearer '+t[w]}),timeout=10).read()
json.dump({'tokens':t,'users':ids,'channels':ch,'base':base,'pw':PW},open(R/'state.json','w'))
