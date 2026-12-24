// node drv.js: Alex (a) and Mira (m) signed in; POST code to 53111, run with (p,m,S,W,shot)
const {open}=require('./lib');const http=require('http');
(async()=>{const p=await open('Alex',53101,{len:600});const m=await open('Mira',53102,{len:600});
 p.setDefaultTimeout(3500);m.setDefaultTimeout(3500);
 http.createServer((q,r)=>{let b='';q.on('data',d=>b+=d);q.on('end',async()=>{const at=p.log.length;let out;
  try{delete require.cache[require.resolve('../screens.js')];const S=require('../screens.js');const f=new (Object.getPrototypeOf(async()=>{}).constructor)('p','m','S','W','shot',b);
   out=await Promise.race([f(p,m,S,ms=>p.waitForTimeout(ms),p.shot),new Promise((_,j)=>setTimeout(()=>j(new Error('snippet timeout')),110000))])}catch(e){out='ERR '+(e.stack||e.message).slice(0,900)}
  r.setHeader('content-type','text/plain; charset=utf-8');r.end((typeof out==='string'?out:JSON.stringify(out,null,1)??'')+'\n--log--\n'+p.log.slice(at).map(l=>`[${l.k}] ${l.t}`).join('\n')+'\n')})}).listen(53111,'127.0.0.1',()=>console.log('ready'));
 })().catch(e=>{console.error(e);process.exit(1)});
