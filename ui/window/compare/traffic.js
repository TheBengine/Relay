// Everything a window sends while the screens are driven: requests, commands of the live connection, methods of the program.
//   node traffic.js --base http://127.0.0.1:53101 [--mira http://127.0.0.1:53102] --out own.json [--only friends/]
//   node traffic.js --diff ref.json own.json      what one sends and the other does not, screen by screen
// Each window needs a rig of its own (rig/up.sh), started anew, or what the first did shows in the second.
const fs = require('fs');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const at = process.argv.indexOf('--diff');
if (at > 0) {
	const [ref, own] = process.argv.slice(at + 1, at + 3).map(f => JSON.parse(fs.readFileSync(f)));
	// The order of names inside a message says nothing, and numbers of connections and calls differ.
	const sorted = v => Array.isArray(v) ? v.map(sorted) : v && typeof v === 'object' ? Object.fromEntries(Object.keys(v).sort().map(k => [k, sorted(v[k])])) : v;
	const plain = what => { const i = what.search(/ [{[]/); if (what.includes('"synced_preferences"')) return what.slice(0, i) + ' preferences'; if (/"os_version"/.test(what)) return 'ws identify'; if (i < 0) return what;
		let v; try { v = JSON.parse(what.slice(i + 1).replace(/:#(?=[,}])/g, ':0')); } catch { return what; }
		if (what.startsWith('ws')) { delete v.conn; if (v.op === 'relay.invoke') delete v.id; if (typeof v.text === 'string') try { v.text = JSON.parse(v.text.replace(/:#(?=[,}])/g, ':0')); if (v.text.op === 1) return ''; } catch {} }
		return what.slice(0, i + 1) + JSON.stringify(sorted(v)); };
	for (const all of [ref, own]) for (const n in all) all[n] = all[n].map(x => ({...x, what: plain(x.what)})).filter(x => x.what);
	const count = l => l.reduce((m, x) => m.set(x.what, (m.get(x.what) || 0) + 1), new Map());
	let same = 0;
	for (const name of Object.keys(ref)) {
		if (!own[name]) { console.log('## ' + name + ': not driven in the second'); continue; }
		const [a, b] = [count(ref[name]), count(own[name])], lines = [];
		for (const k of new Set([...a.keys(), ...b.keys()])) if (a.get(k) !== b.get(k)) lines.push(`  ${a.get(k) || 0} -> ${b.get(k) || 0}  ${k}`);
		const order = l => l.filter(x => !/^GET|^ws/.test(x.what)).map(x => x.what).join('\n');
		if (!lines.length && order(ref[name]) !== order(own[name])) lines.push('  same, in another order');
		if (lines.length) console.log('## ' + name + '\n' + lines.join('\n')); else same++;
	}
	console.log(`${same} of ${Object.keys(ref).length} screens the same`);
	process.exit(0);
}
const {open} = require('./rig/lib.js');
const {screens} = require('./screens.js');
const ids = new Map(), port = u => +new URL(u).port, only = arg('only', '');
const clean = s => String(s).replace(/https?:\/\/127\.0\.0\.1:\d+/g, '').replace(/"(nonce|token|session_id|connection_id|timestamp|since|seq)":\s*("[^"]*"|\d+)/g, '"$1":#').replace(/\d{4}-\d\d-\d\dT[\d:.]+Z?/g, 'WHEN')
	.replace(/\d{15,}/g, 'ID').replace(/[0-9a-f]{8}-[0-9a-f-]{27}|[0-9a-f]{32,}/g, '#').replace(/\b1[78]\d{11}\b/g, 'MS').slice(0, 4000);
(async () => {
	const all = {}; let now = all['app/start'] = [], since = Date.now();
	const add = what => now.push({ms: Date.now() - since, what: clean(what)});
	const watch = p => {
		p.on('request', r => { const u = new URL(r.url()); if (/^(data|blob):/.test(r.url()) || /^\/(assets|media|fonts)\//.test(u.pathname) || /\.(js|css|wasm|png|webp|svg|woff2?|ico)$/.test(u.pathname)) return;
			let body = ''; try { body = r.postData() || ''; } catch {} if (/^-{4,}/.test(body)) body = '[form]'; add(`${r.method()} ${u.pathname}${u.search} ${body}`); });
		p.on('websocket', ws => { add('ws open ' + new URL(ws.url()).pathname); ws.on('framesent', f => { const t = typeof f.payload === 'string' ? f.payload : '[bytes]'; if (!/"op":\s*1\b/.test(t)) add('ws ' + t); }); });
	};
	const p = await open('Alex', port(arg('base', 'http://127.0.0.1:53101')), {len: 300}); p.setDefaultTimeout(8000);
	const m = arg('mira', '') ? await open('Mira', port(arg('mira'))) : null; if (m) m.setDefaultTimeout(6000);
	watch(p); since = Date.now(); await p.reload(); await p.waitForTimeout(6000);
	await screens['start/encryption-accepted'](p, {m}).catch(() => {});
	for (const n of Object.keys(screens).filter(n => only.split(',').some(o => n.startsWith(o)))) {
		now = all[n] = []; since = Date.now(); let timer;
		await Promise.race([screens[n](p, {m}), new Promise((_, j) => { timer = setTimeout(() => j(new Error('over 45 s')), 45000); })]).catch(e => now.push({ms: 0, what: 'FAILED ' + clean(e.message.split('\n')[0]).slice(0, 120)})); clearTimeout(timer);
		await p.waitForTimeout(400); fs.writeFileSync(arg('out', 'traffic.json'), JSON.stringify(all, null, 1));
	}
	process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
