// open(port,user) -> page with recorded problems
const {chromium}=require('playwright');
exports.open=async(user='Alex',port=user==='Alex'?53101:53102,o={})=>{
  const b=await chromium.launch({args:['--use-fake-ui-for-media-stream','--use-fake-device-for-media-stream','--autoplay-policy=no-user-gesture-required']});
  const c=await b.newContext({viewport:{width:1440,height:900},serviceWorkers:'block',locale:'en-GB'});
  await c.grantPermissions(['clipboard-read','clipboard-write','microphone','camera']);const p=await c.newPage(); const log=[]; p.log=log; p.tag='';
  const add=(k,t)=>{log.push({at:p.tag,k,t:String(t).slice(0,o.len||400)})};
  p.on('console',m=>{if(m.type()==='error'||(o.warn&&m.type()==='warning'))add('console',m.text())});
  p.on('pageerror',e=>add('pageerror',(e.stack||e.message)));
  p.on('response',async r=>{const s=r.status(),u=r.url();if(s>=400){let t='';try{t=(await r.text()).slice(0,200)}catch{}add('http',`${s} ${r.request().method()} ${u.replace(/^https?:\/\/[^/]+/,'')} ${t}`)}
    const tm=r.request().timing();});
  p.on('requestfinished',r=>{const t=r.timing().responseEnd;if(t>800)add('slow',`${Math.round(t)}ms ${r.method()} ${r.url().replace(/^https?:\/\/[^/]+/,'')}`)});
  p.shot=async n=>p.screenshot({path:`/tmp/rw/inventory/rig/shots/${n}.png`});
  p.txt=()=>p.evaluate(()=>document.body.innerText);
  await p.goto(`http://127.0.0.1:${port}/`);
  if(!o.nologin){
    p.tag='login';
    await p.waitForSelector('input,button',{timeout:30000});
    await exports.login(p,user);
  }
  p.close_=()=>b.close(); return p;
};
exports.login=async(p,user)=>{
  const u=p.getByText('Sign in with username');
  await p.waitForTimeout(1500);
  if(await u.count()) await u.first().click();
  const i=p.locator('input'); await i.first().waitFor({timeout:15000});
  const n=await i.count(); if(n>1) await i.nth(0).fill(user);
  await i.nth(n-1).fill('Proof-Password-2026!'); await i.nth(n-1).press('Enter');
  await p.waitForURL(u=>u.pathname.startsWith('/channels'),{timeout:30000}); await p.waitForTimeout(2500);
};
exports.login=async(p,user)=>{
  await p.waitForTimeout(1500);
  if(new URL(p.url()).pathname.startsWith('/channels')) return;
  await p.getByText('Continue as guest').click({timeout:20000});
  await p.getByText('Saved servers and other options').click();
  await p.getByRole('button',{name:'The Commons'}).last().click();
  await p.waitForTimeout(700); if(p.stage) await p.shot('login-form');
  const ok=()=>new URL(p.url()).pathname.startsWith('/channels');
  const pw=p.locator('input[type=password]');
  for(let i=0;i<60&&!ok()&&!(await pw.count());i++) await p.waitForTimeout(200);
  if(!ok()){const t=p.locator('input[type=text]:visible');if(await t.count())await t.last().fill(user);await pw.last().fill('Proof-Password-2026!');await p.locator('[role=dialog]').getByRole('button',{name:'Sign in',exact:true}).click();}
  await p.waitForURL(u=>u.pathname.startsWith('/channels'),{timeout:15000}); await p.waitForTimeout(2500);
  try{await p.getByRole('button',{name:'Accept and continue'}).click({timeout:3000})}catch{}
};
