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
	const p = await open('Alex', +new URL(arg('base', 'http://127.0.0.1:53101')).port), rounds = +arg('rounds', 5);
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
	const there = () => p.waitForSelector('[role=list][aria-label^="Messages in"] [role=article]', {timeout: 20000});
	await require('./screens.js').screens['start/encryption-accepted'](p, {}); await there();
	for (let r = 0; r < rounds; r++) {
		for (const n of ['channel workshop', 'channel general', 'friends page', 'back to community']) await step(n);
		const edit = p.locator('[contenteditable=true]:visible').last();
		if (await edit.count()) {
			await edit.click(); await p.waitForTimeout(200); const a = await work(), text = 'the quick brown fox jumps over it '; await p.keyboard.type(text); await p.waitForTimeout(300);
			note('typing, per key', NaN, (await work() - a) / text.length); await p.keyboard.press('Control+A'); await p.keyboard.press('Delete'); await p.waitForTimeout(200);
		}
	}
	await cdp.send('HeapProfiler.collectGarbage'); const heap = await cdp.send('Runtime.getHeapUsage'), nodes = (await cdp.send('Performance.getMetrics')).metrics.find(m => m.name === 'Nodes').value;
	for (let r = 0; r < rounds; r++) for (const kind of ['start, nothing cached', 'start, cached']) {
		if (kind.endsWith('nothing cached')) await cdp.send('Network.clearBrowserCache');
		await p.reload({waitUntil: 'commit'}); // The present window first shows a kept picture of the last screen (#fluxer-boot-frame). It is usable once that is gone.
		await there(); const seen = await p.evaluate(() => performance.now()); const t = await (await p.waitForFunction(() => !document.getElementById('fluxer-boot-frame') && document.querySelector('#root [contenteditable=true]') && document.querySelector('#root [role=article]') && performance.now(), null, {timeout: 20000})).jsonValue(); await p.waitForTimeout(1500);
		note(kind + ': seen', seen, NaN); note(kind + ': usable', t, await work());
	}
	for (const [n, v] of Object.entries(out)) console.log(n.padEnd(32), 'shown', Number.isNaN(v.shown[0]) ? '     -' : mid(v.shown).toFixed(0).padStart(6), 'ms   work', (Number.isNaN(v.work[0]) ? '-' : mid(v.work).toFixed(1)).padStart(7), 'ms', v.shown.includes(-1) ? '  FAILED ' + v.shown.filter(x => x === -1).length : '');
	console.log('memory: script', (heap.usedSize / 1e6).toFixed(1), 'MB, buffers and wasm', (heap.backingStorageSize / 1e6).toFixed(1), 'MB, embedder', (heap.embedderHeapUsedSize / 1e6).toFixed(1), 'MB,', nodes, 'nodes');
	await p.close_(); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
