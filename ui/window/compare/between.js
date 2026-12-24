// Several people at once: runs the steps of steps-between.js in every person's window, and after each step keeps what
// EVERY window shows and what happened there: sounds, notifications, the title, requests that change something, faults.
//   node between.js --out <folder> [--only friends/,dm/] [--port 53300] (rig/people.py must run; scripts/between.sh does all of it)
const fs = require('fs'), path = require('path');
const {open} = require('./rig/lib.js');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const {steps, signIn} = require('./steps-between.js');
const out = arg('out', __dirname + '/out/between/x'), only = arg('only', ''), PORT = +arg('port', 53300), pcs = arg('pcs', 'noor,mira,jonas').split(',');
const ask = q => fetch(`http://127.0.0.1:${PORT + 20}/${q}`).then(r => r.text()).then(t => { if (t.startsWith('ERROR')) throw new Error(q + ': ' + t); return t; });
// Playwright's pages all believe they are looked at, so who looks is told here; a sound counts when it starts to play.
const watch = () => {
	let looks = true; document.hasFocus = () => looks;
	window.__look = on => { looks = on; window.dispatchEvent(new Event(on ? 'focus' : 'blur')); };
	window.__heard = []; const play = HTMLMediaElement.prototype.play;
	HTMLMediaElement.prototype.play = function () { const src = this.currentSrc || this.src; if (src && !src.startsWith('blob:')) window.__heard.push(src.replace(/^.*\/|-[\w-]{8}(?=\.\w+$)/g, '') + (this.loop ? ' (loop)' : '')); return play.call(this); };
};
// Names in order, so that who writes the object does not matter.
const body = t => { try { return JSON.stringify(JSON.parse(t), (k, v) => /^synced_preferences/.test(k) ? 'PREFERENCES' : v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort()) : v).slice(0, 400); } catch { return t.slice(0, 300); } };
const mask = t => t.replace(/(github\.io\/Relay\/#)v=[^") ]*/g, '$1INVITATION').replace(/\[\d\d:\d\d:\d\d\]/g, '[TIME]').replace(/\n\s+at [\s\S]*/, '').replace(/\b\d{15,20}\b/g, 'ID').replace(/\b[0-9a-f]{8}-[0-9a-f-]{27}\b/g, 'UUID').replace(/https?:\/\/127\.0\.0\.1:\d+/g, 'HOST').replace(/"nonce":"[^"]*"/g, '"nonce":"N"');
(async () => {
	const w = {ask, PORT, pcs, at: {}}; const did = {}, got = {};
	const start = async pc => {
		const port = PORT + 1 + pcs.indexOf(pc); did[pc] = did[pc] || []; got[pc] = got[pc] || [];
		const p = await open(pc, port, {nologin: true, len: 300}); p.setDefaultTimeout(8000);
		p.on('websocket', s => s.on('framesent', f => { const t = String(f.payload); if (!/"relay\.invoke"/.test(t)) return; try { const {method, params} = JSON.parse(t); if (/notify|sound|cue|play/i.test(method)) did[pc].push('Relay ' + method + ' ' + mask(body(JSON.stringify(params)))); } catch {} }));
		p.on('request', r => { if (r.method() === 'GET' || !/\/api\//.test(r.url())) return; if (/\/(science|telemetry|metrics)/.test(r.url())) return; did[pc].push('asked ' + mask(`${r.method()} ${new URL(r.url()).pathname.replace(/^.*?\/api\/v\d+/, '')} ${body(r.postData() || '')}`)); });
		p.on('response', r => { if (r.request().method() === 'GET' && /\/api\/v\d/.test(r.url())) got[pc].push(`${new Date().toISOString().slice(17, 23)} ${r.status()} ${new URL(r.url()).pathname.replace(/^.*?\/api\/v\d+/, '')}`); });
		await p.addInitScript(watch); await p.reload(); w[pc] = p; return p;
	};
	if (!only.startsWith('friends/')) await ask('know'); // the friends/ steps do this by hand
	w.start = start; for (const pc of pcs) await start(pc);
	// Relay always answers a sign-in on port 4583, so only one PC of all rigs can sign in at a time.
	const lock = require('os').tmpdir() + '/between-sign-in'; const mine = () => { try { fs.mkdirSync(lock); return true; } catch { return Date.now() - (fs.statSync(lock, {throwIfNoEntry: false})?.mtimeMs ?? 0) > 90000 && (fs.rmSync(lock, {recursive: true, force: true}), false); } };
	for (const pc of pcs) { while (!mine()) await w[pc].waitForTimeout(300); try { await signIn(w, pc); } finally { fs.rmSync(lock, {recursive: true, force: true}); } } await w[pcs[0]].waitForTimeout(1500);
	const names = Object.keys(steps).filter(n => only.split(',').some(o => n.startsWith(o))), log = {}; let ok = 0;
	for (const n of names) {
		for (const pc of pcs) { did[pc].length = 0; got[pc].length = 0; w[pc].log.length = 0; await w[pc].evaluate(() => { window.__heard.length = 0; }).catch(() => {}); }
		const t = Date.now(); let err = '', timer;
		try { await Promise.race([steps[n](w), new Promise((_, j) => { timer = setTimeout(() => j(new Error('over 60 s')), 60000); })]); }
		catch (e) { err = e.message.replace(/\x1b\[\d+m/g, '').split('\n').filter(Boolean).slice(0, 4).join(' | ').slice(0, 320); } clearTimeout(timer);
		await w[pcs[0]].waitForTimeout(1500); log[n] = {err};
		await Promise.all(pcs.map(async pc => {
			const p = w[pc], f = path.join(out, pc, n); fs.mkdirSync(path.dirname(f), {recursive: true});
			fs.writeFileSync(f + '.html', await p.evaluate(() => document.documentElement.outerHTML)); await p.screenshot({path: f + '.png'}).catch(() => {});
			// Requests of one step may leave in another order.
			log[n][pc] = {title: await p.title(), heard: await p.evaluate(() => window.__heard), did: [...did[pc]].sort(), got: [...got[pc]], faults: p.log.filter(x => x.k !== 'slow').map(x => mask(x.k + ' ' + x.t))};
		}));
		fs.writeFileSync(path.join(out, 'events.json'), JSON.stringify(log, null, 1)); if (!err) ok++; console.log(`${err ? 'FAIL' : 'ok  '} ${n} ${Date.now() - t}ms ${err}`);
		for (const pc of pcs) for (const x of log[n][pc].faults.filter(x => x.startsWith('pageerror'))) console.log('       ' + pc + ' ' + x.slice(0, 300));
	}
	console.log(`${ok} of ${names.length} steps`); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
