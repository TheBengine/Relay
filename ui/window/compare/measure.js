// How quick and how large a window is, measured the same way for both:
//   node compare/measure.js --base http://127.0.0.1:53101 [--rounds 3]
// Prints medians: start (cold and warm) until the messages stand there, going
// between channels and pages, opening the settings, typing, and memory.
// "shown": milliseconds from the click until the wanted elements are in the page
// and painted. "work": processor time of the page for it, which varies less.
const {open} = require('./rig/lib.js');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const mid = a => [...a].sort((x, y) => x - y)[a.length >> 1];
(async () => {
	let p = await open('Alex', +new URL(arg('base', 'http://127.0.0.1:53101')).port), rounds = +arg('rounds', 5);
	const cdp = await p.context().newCDPSession(p); await cdp.send('Performance.enable', {timeDomain: 'threadTicks'});
	const work = async () => (await cdp.send('Performance.getMetrics')).metrics.find(m => m.name === 'TaskDuration').value * 1000;
	const list = n => `[role=list][aria-label="Messages in ${n}"] [role=article]`, item = n => `[data-flx="app.generic-channel-item.focus-target"][aria-label^="${n}"]`;
	const steps = {
		'channel general': [item('general'), list('general')], 'channel workshop': [item('workshop'), list('workshop')],
		'friends page': ['[data-flx="app.sidebar-nav.fluxer-button.fluxer-button.select"]', '[role=tab]'],
		'back to community': ['[data-flx="app.sidebar-nav.guild-list-item.focusable-button.button.select"],[aria-label^="The Commons"]', '[role=list][aria-label^="Messages in"] [role=article]'],
	};
	const act = (from, to) => p.evaluate(([from, to]) => new Promise(done => {
		const el = [...document.querySelectorAll(from)].find(e => e.getClientRects().length); if (!el) return done(-1);
		const b = el.getBoundingClientRect(), at = {bubbles: true, cancelable: true, button: 0, clientX: b.x + b.width / 2, clientY: b.y + b.height / 2};
		const begin = performance.now(), hit = document.elementFromPoint(at.clientX, at.clientY) ?? el;
		for (const t of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) hit.dispatchEvent(new (t[0] === 'p' ? PointerEvent : MouseEvent)(t, at));
		const look = () => { if (document.querySelector(to)) requestAnimationFrame(() => { const c = new MessageChannel(); c.port1.onmessage = () => done(performance.now() - begin); c.port2.postMessage(0); }); else if (performance.now() - begin < 5000) setTimeout(look, 0); else done(-1); };
		look();
	}), [from, to]);
	const out = {}, note = (n, shown, w) => { (out[n] ??= {shown: [], work: []}).shown.push(shown); out[n].work.push(w); };
	const step = async (n, m = n) => { const a = await work(), t = await act(...steps[n]); await p.waitForTimeout(500); note(m, t, await work() - a); };
	await require('./screens.js').screens['start/encryption-accepted'](p, {}); await p.waitForSelector('[role=list][aria-label^="Messages in"] [role=article]', {timeout: 20000});
	for (let r = 0; r < rounds; r++) {
		for (const n of ['channel workshop', 'channel general', 'friends page', 'back to community']) await step(n);
		const edit = p.locator('[contenteditable=true]:visible').last();
		if (await edit.count()) {
			await edit.click(); await p.waitForTimeout(200); const a = await work(), text = 'the quick brown fox jumps over it '; await p.keyboard.type(text); await p.waitForTimeout(300);
			note('typing, per key', NaN, (await work() - a) / text.length); await p.keyboard.press('Control+A'); await p.keyboard.press('Delete'); await p.waitForTimeout(200);
		}
	}
	await cdp.send('HeapProfiler.collectGarbage'); const heap = await cdp.send('Runtime.getHeapUsage'), nodes = (await cdp.send('Performance.getMetrics')).metrics.find(m => m.name === 'Nodes').value;
	const private_ = async () => {
		const all = (await (await p.context().browser().newBrowserCDPSession()).send('SystemInfo.getProcessInfo')).processInfo.filter(o => o.type === 'renderer');
		return Math.max(...all.map(o => +/^Private_Dirty:\s+(\d+)/m.exec(require('fs').readFileSync(`/proc/${o.id}/smaps_rollup`, 'utf8'))[1])) / 1e3;
	};
	const used = await private_();
	// Looked at in the page at every frame: Playwright's own waiting looks only every half second.
	// The present window first shows a kept picture of the last screen (#fluxer-boot-frame). It is usable once that is gone.
	await p.context().addInitScript(() => {
		window.started = {};
		const look = () => {
			const at = '[role=list][aria-label^="Messages in"] [role=article]', message = document.querySelector(at) ?? document.getElementById('fluxer-boot-frame')?.shadowRoot?.querySelector(at);
			if (message?.checkVisibility({opacityProperty: true, visibilityProperty: true})) started.seen ??= performance.now();
			if (!document.getElementById('fluxer-boot-frame') && document.querySelector('#root [contenteditable=true]') && document.querySelector('#root [role=article]')) started.usable = performance.now(); else requestAnimationFrame(look);
		};
		requestAnimationFrame(look);
	});
	// Chromium keeps what it compiled only after a file has come from its cache, so the third start differs from the second.
	for (let r = 0; r < rounds; r++) for (const kind of ['start, nothing cached', 'start, second time', 'start, third time']) {
		if (kind.endsWith('nothing cached')) await cdp.send('Network.clearBrowserCache');
		await p.reload({waitUntil: 'commit'});
		const {seen, usable} = await (await p.waitForFunction(() => window.started?.usable && started, null, {timeout: 20000})).jsonValue(); await p.waitForTimeout(2000);
		note(kind + ': seen', seen, NaN); note(kind + ': usable', usable, await work());
		// The first visit after a start: its messages are not in the page yet and come from the server.
		await step('channel workshop', 'workshop, not loaded'); await step('channel general', 'general again');
	}
	// Opened anew, as when Relay is started: a reload also has to take the old page down, and that time is in its numbers.
	const url = p.url(), context = p.context(), close = p.close_;
	for (let r = 0; r < rounds + 4; r++) {
		await p.close(); await new Promise(done => setTimeout(done, 500)); p = await context.newPage(); await p.goto(url, {waitUntil: 'commit'});
		const {seen, usable} = await (await p.waitForFunction(() => window.started?.usable && started, null, {timeout: 20000})).jsonValue(); await p.waitForTimeout(2000);
		note('opened anew: seen', seen, NaN); note('opened anew: usable', usable, NaN);
	}
	const loaded = await p.evaluate(() => {
		const sum = {}; for (const e of performance.getEntriesByType('resource')) { const kind = /\.(js|css|wasm|woff2)$/.exec(e.name.split('?')[0])?.[1]; if (kind) sum[kind] = (sum[kind] ?? 0) + e.decodedBodySize; }
		return Object.entries(sum).map(([kind, bytes]) => `${kind} ${(bytes / 1e6).toFixed(1)} MB`).join(', ');
	});
	for (const [n, v] of Object.entries(out)) console.log(n.padEnd(32), 'shown', Number.isNaN(v.shown[0]) ? '     -' : mid(v.shown).toFixed(0).padStart(6), 'ms   work', (Number.isNaN(v.work[0]) ? '-' : mid(v.work).toFixed(1)).padStart(7), 'ms', v.shown.includes(-1) ? '  FAILED ' + v.shown.filter(x => x === -1).length : '');
	console.log('memory: script', (heap.usedSize / 1e6).toFixed(1), 'MB, buffers', (heap.backingStorageSize / 1e6).toFixed(1), 'MB, embedder', (heap.embedderHeapUsedSize / 1e6).toFixed(1), 'MB,', nodes, 'nodes');
	console.log('memory of the page\'s process:', used.toFixed(0), 'MB');
	console.log('read during a start:', loaded);
	await close(); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
