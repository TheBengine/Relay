// Runs screens.js against a rig and keeps DOM + picture (and, with --cov, JS coverage) of every screen.
//   node run.js --base http://127.0.0.1:53101 [--mira http://127.0.0.1:53102] --out reference [--only friends/] [--cov cov]
// --user/--mira must be signed in or signed out rigs of rig/seed.py (names, texts and order are fixed there).
const fs = require('fs'), path = require('path');
const {open} = require('./rig/lib.js');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const {screens} = require(path.resolve(arg('screens', __dirname + '/screens.js')));
const out = arg('out', __dirname + '/reference'), only = arg('only', ''), cov = arg('cov', ''), limit = +arg('limit', 45000);
const port = u => +new URL(u).port;
const log = [];
class Cov {
	async start(p) { this.s = await p.context().newCDPSession(p); this.src = new Map(); this.hit = new Map(); this.per = {}; this.fn = new Map();
		await this.s.send('Profiler.enable'); await this.s.send('Debugger.enable').catch(() => {});
		await this.s.send('Profiler.startPreciseCoverage', {callCount: true, detailed: true}); }
	// keep, per screen, which functions ran, and the union of executed characters per script
	async take(name) {
		const {result} = await this.s.send('Profiler.takePreciseCoverage'); const ran = [];
		for (const r of result) {
			if (!/\/assets\/.*\.js/.test(r.url)) continue; const f = path.basename(new URL(r.url).pathname);
			let end = 0; for (const x of r.functions) end = Math.max(end, x.ranges[0].endOffset);
			let a = this.hit.get(f); if (!a) this.hit.set(f, a = new Uint8Array(end + 1)); if (a.length <= end) { const b = new Uint8Array(end + 1); b.set(a); this.hit.set(f, a = b); }
			for (const x of r.functions) {
				const [o] = x.ranges; if (!o.count) continue;
				const k = f + ':' + o.startOffset + ':' + o.endOffset; let id = this.fn.get(k); if (id === undefined) { id = this.fn.size; this.fn.set(k, id); } ran.push(id);
				// functions come outermost first, so paint each into a scratch of its own range list
				const evs = x.ranges.map(q => q).sort((m, n) => m.startOffset - n.startOffset || n.endOffset - m.endOffset);
				const st = []; let pos = o.startOffset;
				const paint = to => { if (st.length && st[st.length - 1].count) for (let i = pos; i < to; i++) a[i] |= 2; pos = to; };
				for (const q of evs) { while (st.length && st[st.length - 1].endOffset <= q.startOffset) { paint(st[st.length - 1].endOffset); st.pop(); } paint(q.startOffset); st.push(q); }
				while (st.length) { paint(st[st.length - 1].endOffset); st.pop(); }
			}
		}
		this.per[name] = ran;
	}
	save(d) { fs.mkdirSync(d, {recursive: true}); fs.writeFileSync(d + '/fn.json', JSON.stringify([...this.fn.keys()])); fs.writeFileSync(d + '/per.json', JSON.stringify(this.per)); }
}
(async () => {
	const p = await open('Alex', port(arg('base', 'http://127.0.0.1:53101')), {len: 300, nologin: !!arg('nologin', '')}); p.setDefaultTimeout(+arg("timeout", 8000));
	const m = arg('mira', '') ? await open('Mira', port(arg('mira'))) : null; if (m) m.setDefaultTimeout(6000);
	const c = cov ? new Cov() : null; if (c) { await c.start(p); await p.reload(); await p.waitForTimeout(6000); await c.take('app/start'); }
	// the notice about the open community is answered first, as everything after it needs that
	if (screens['start/encryption-accepted'] && only && !only.split(',').some(o => 'start/encryption-accepted'.startsWith(o))) await screens['start/encryption-accepted'](p, {m}).catch(e => console.log('prep', e.message.slice(0, 200)));
	const names = Object.keys(screens).filter(n => only.split(',').some(o => n.startsWith(o))); let ok = 0;
	for (const n of names) {
		const at = p.log.length, t = Date.now(); let err = '';
		let timer; try { await Promise.race([screens[n](p, {m}), new Promise((_, j) => { timer = setTimeout(() => j(new Error('over ' + limit + ' ms')), limit); })]); } catch (e) { err = e.message.replace(/\x1b\[\d+m/g, '').split('\n').filter(Boolean).slice(0, 3).join(' | ').slice(0, 260); } clearTimeout(timer);
		const f = path.join(out, n);
		// pictures that are still on their way would make two runs differ
		if (!err) { await p.waitForFunction(() => [...document.images].every(i => i.complete || !i.getClientRects().length), null, {timeout: 3000}).catch(() => {}); await p.waitForTimeout(150); }
		if (!err) { fs.mkdirSync(path.dirname(f), {recursive: true}); fs.writeFileSync(f + '.html', await p.evaluate(() => document.documentElement.outerHTML)); for (const [i, q] of p.frames().slice(1).entries()) { const h = await q.content().catch(() => ''); if (h.length > 500) fs.writeFileSync(`${f}.frame${i + 1}.html`, h); }
			await p.screenshot({path: f + '.png'}).catch(e => { err = e.message; }); }
		if (c) await c.take(n);
		if (!err) ok++;
		const l = {n, ms: Date.now() - t, err, log: p.log.slice(at).filter(x => x.k !== 'slow').map(x => x.k + ' ' + x.t)}; log.push(l);
		console.log(`${err ? 'FAIL' : 'ok  '} ${n} ${l.ms}ms ${err}${l.log.length ? '\n       ' + l.log.slice(0, 3).join('\n       ').slice(0, 500) : ''}`);
		if (c && log.length % 20 === 0) c.save(cov);
	}
	if (c) c.save(cov);
	fs.writeFileSync(path.join(out, (only ? only.replace(/\W+/g, '_').slice(0, 60) : 'all') + '-run.json'), JSON.stringify(log, null, 1));
	console.log(`${ok} of ${names.length} screens`); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
