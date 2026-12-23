// Where the time of a switch between two channels with 40 messages each goes:
//   node compare/switch.js --base http://127.0.0.1:53101 [--rounds 8] [--profile file.cpuprofile] [--slow 4]
// Posts the messages first if they are not there. "shown" is measured as in scripts/try-window.py, which runs on Windows.
// The parts come from Chromium's own trace of the page's main thread, per switch: script (of it the wasm), style, layout, paint.
// For names in the profile: KEEP_NAMES=1 scripts/window.sh --release
const fs = require('fs'), path = require('path'), {open} = require('./rig/lib.js');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const mid = a => [...a].sort((x, y) => x - y)[a.length >> 1];
const port = +new URL(arg('base', 'http://127.0.0.1:53101')).port, rig = process.env.RIG_DIR ?? path.join(__dirname, 'rig/run');
const names = ['general', 'planning'], rounds = +arg('rounds', 8);
async function fill() {
	const {tokens, base, channels, general} = JSON.parse(fs.readFileSync(path.join(rig, 'state.json'))), mark = path.join(rig, 'filled');
	if (fs.existsSync(mark)) return;
	for (let i = 0; i < 40; i++) for (const [n, id] of [['general', general], ['planning', channels.planning]]) for (;;) {
		const r = await fetch(base + '/api/messages', {method: 'POST', headers: {'content-type': 'application/json', authorization: 'Bearer ' + tokens[n === 'general' ? 1 : 0]},
			body: JSON.stringify({content: `Line ${i} with **bold**, \`code\` and a :smile:`, client_id: crypto.randomUUID().replaceAll('-', ''), channel_id: id})});
		if (r.ok) break; if (r.status !== 429) throw new Error(await r.text()); await new Promise(done => setTimeout(done, 1500));
	}
	fs.writeFileSync(mark, '');
}
(async () => {
	await fill();
	const p = await open('Alex', port), cdp = await p.context().newCDPSession(p);
	await require('./screens.js').screens['start/encryption-accepted'](p, {}); await p.waitForSelector('[role=list][aria-label^="Messages in"] [role=article]', {timeout: 20000});
	const go = name => p.evaluate(async name => {
		const row = [...document.querySelectorAll('[data-flx="app.generic-channel-item.focus-target"]')].find(e => (e.getAttribute('aria-label') || '').startsWith(name));
		if (!row) return null; const from = performance.now(); row.click(); const sync = performance.now() - from;
		while (performance.now() - from < 5000) {
			await new Promise(requestAnimationFrame); const field = document.querySelector('[contenteditable=true][role=textbox]');
			if (field && (field.getAttribute('aria-label') || '').includes(name)) { await new Promise(requestAnimationFrame); return [performance.now() - from, sync]; }
		}
		return null;
	}, name);
	for (const n of [...names, ...names]) { await go(n); await p.waitForTimeout(700); }
	if (arg('slow')) await cdp.send('Emulation.setCPUThrottlingRate', {rate: +arg('slow')});
	const events = [], browser = await p.context().browser().newBrowserCDPSession(); browser.on('Tracing.dataCollected', e => events.push(...e.value));
	await browser.send('Tracing.start', {traceConfig: {includedCategories: ['devtools.timeline', 'blink.user_timing']}, transferMode: 'ReportEvents'});
	if (arg('profile')) { await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', {interval: 200}); await cdp.send('Profiler.start'); }
	const shown = [], sync = [];
	for (let r = 0; r < rounds; r++) for (const n of names) { const t = await go(n); if (!t) throw new Error('no switch to ' + n); shown.push(t[0]); sync.push(t[1]); await p.waitForTimeout(500); }
	if (arg('profile')) fs.writeFileSync(arg('profile'), JSON.stringify((await cdp.send('Profiler.stop')).profile));
	const over = new Promise(done => browser.once('Tracing.tracingComplete', done)); await browser.send('Tracing.end'); await over;
	if (arg('trace')) fs.writeFileSync(arg('trace'), JSON.stringify(events));
	// The thread that ran the most is the page's. Time of an event without the events inside it.
	const busy = {}; for (const e of events) if (e.ph === 'X' && e.dur) busy[e.pid + ':' + e.tid + (e.name === 'FunctionCall' ? '' : '?')] = (busy[e.pid + ':' + e.tid + (e.name === 'FunctionCall' ? '' : '?')] ?? 0) + e.dur;
	const main = Object.entries(busy).filter(([k]) => !k.endsWith('?')).sort((a, b) => b[1] - a[1])[0][0], own = {}, stack = [], count = {};
	for (const e of events.filter(e => e.ph === 'X' && e.pid + ':' + e.tid === main).sort((a, b) => a.ts - b.ts || (b.dur ?? 0) - (a.dur ?? 0))) {
		while (stack.length && stack.at(-1).end <= e.ts) stack.pop();
		const dur = e.dur ?? 0; own[e.name] = (own[e.name] ?? 0) + dur; count[e.name] = (count[e.name] ?? 0) + 1;
		if (stack.length) own[stack.at(-1).name] -= dur; stack.push({name: e.name, end: e.ts + dur});
	}
	const times = shown.length, line = Object.entries(own).filter(([, t]) => t / times > 200).sort((a, b) => b[1] - a[1]);
	console.log('shown', mid(shown).toFixed(0), 'ms, of it inside the click', mid(sync).toFixed(1), 'ms; all:', shown.map(t => t.toFixed(0)).join(' '));
	for (const [n, t] of line) console.log(n.padEnd(34), (t / times / 1000).toFixed(1).padStart(6), 'ms', (count[n] / times).toFixed(1).padStart(7), 'times');
	console.log('elements', await p.evaluate(() => [document.querySelectorAll('*').length, document.querySelectorAll('[role=article]').length].join(', messages ')));
	await p.close_(); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
