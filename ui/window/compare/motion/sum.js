// sum.js <port-scenario>: what moved without being asked
const fs=require('fs');for(const f of process.argv.slice(2)){const F=JSON.parse(fs.readFileSync(`/tmp/motion/out/${f}.json`));const by={};let prev=null;const list=[];
 for(const x of F){const b=by[x.k]??={frames:0,first:x.t,dts:[],jumps:0,jumpPx:0,split:0,empty:0,partial:0,idle:0,maxn:0,top:null,bot:null,dir:0};b.frames++;b.last=x.t;b.maxn=Math.max(b.maxn,x.n);
  const cov=x.v.reduce((s,[,y,h])=>s+Math.max(0,Math.min(x.c,y+h)-Math.max(0,y)),0)/x.c;if(cov<.05)b.empty++;else if(cov<.6)b.partial++;
  if(prev){b.dts.push(x.t-prev.t);const o=new Map(prev.v.map(v=>[v[0],v[1]]));const d=x.v.filter(v=>o.has(v[0])&&/^M|^n/.test(v[0])).map(v=>v[1]-o.get(v[0]));
   if(d.length){const lo=Math.min(...d),hi=Math.max(...d);if(hi-lo>1.5){b.split++;list.push([x.k,x.t-F[0].t,'split',+lo.toFixed(1),+hi.toFixed(1),x.v[0][0]])}
    const back=x.k=='up'?lo<-2:x.k=='down'?hi>2:Math.abs(lo)>1.5||Math.abs(hi)>1.5;if(back){b.jumps++;b.jumpPx+=Math.max(Math.abs(lo),Math.abs(hi));list.push([x.k,x.t-F[0].t,'jump',+lo.toFixed(1),+hi.toFixed(1),x.v[0][0]])}}
   else if(x.v.length&&prev.v.length)b.none=(b.none||0)+1}
  prev=x;if(x.v[0]){b.top=x.v[0].slice(0,2);b.bot=x.v.at(-1).slice(0,2)}b.y=x.y;b.h=x.h;b.bar=x.bar}
 console.log('==',f);for(const[k,b]of Object.entries(by)){b.dts.sort((a,c)=>a-c);console.log(k.padEnd(7),`frames ${b.frames} in ${b.last-b.first} ms, slowest ${b.dts.slice(-3)}; jumps ${b.jumps} (${b.jumpPx.toFixed(0)} px) split ${b.split} strangers ${b.none||0}; empty ${b.empty} partial ${b.partial}; rows ${b.maxn}; ends ${b.top}..${b.bot} y ${b.y}/${b.h} ${b.bar||''}`)}
 if(process.env.V)console.log(list.slice(0,+process.env.V).map(l=>l.join(' ')).join('\n'))}
