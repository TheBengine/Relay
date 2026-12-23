// How quick calls are and what they cost, measured the same way for both windows:
//   node compare/measure-calls.js --port 53100 [--seconds 10]
// --port is the port of the rig's server; the measured window is Alex's (+1),
// Mira (+2) sits in the call. Prints one JSON line:
//   view:      ms from the click on the voice channel until the call view with the
//              own tile is in the page and painted (median)
//   connected: ms from the same click until the panel says "In voice chat"
//   work:      processor time of the page for joining, in ms
//   quiet, speaking: processor time in ms per second with four people in the call,
//              nobody speaking, and with rings that change four times a second
//   memory:    after one join and leave, and after ten more, collected first
// Two of the four people are made here: the page is told that they are in the
// call, and who speaks. Everything else is the real server and window program.
const {open} = require('./rig/lib.js'), {screens} = require('./screens.js');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const mid = a => [...a].sort((x, y) => x - y)[a.length >> 1], round = (v, n = 0) => +v.toFixed(n);
const LOUNGE = '[data-flx="app.generic-channel-item.focus-target"][aria-label^="Lounge"]', TILE = '[data-flx$="tile-click"]';
const GENERAL = LOUNGE.replace('Lounge', 'general'), LIST = '[role=list][aria-label="Messages in general"] [role=article]';
const LEAVE = '[data-flx="voice.voice-connection-status.voice-connection-status-inner.control-button"][aria-label="Disconnect"]';
(async () => {
	const port = +arg('port', 53100), p = await open('Alex', port + 1), m = await open('Mira', port + 2);
	for (const q of [p, m]) await screens['start/encryption-accepted'](q, {m});
	// The page's one connection to the window program, to tell it more than happened.
	let tell, wrap, users = {}, state, made = [];
	await p.routeWebSocket(/__relay\/host/, ws => {
		const server = ws.connectToServer(); tell = o => ws.send(JSON.stringify(o)); ws.onMessage(t => server.send(t));
		server.onMessage(raw => {
			const outer = typeof raw === 'string' ? JSON.parse(raw) : {}; if (outer.kind !== 'ws.text') return ws.send(raw);
			const inner = JSON.parse(outer.text);
			// The whole community comes again every five seconds, and would take the made people out.
			if (made.length && inner.t === 'GUILD_SYNC') { inner.d.voice_states.push(...made); outer.text = JSON.stringify(inner); ws.send(JSON.stringify(outer)); } else ws.send(raw);
			for (const g of [inner.d, ...inner.d?.guilds ?? []]) for (const {user} of g?.members ?? []) users[user.username] = user.id;
			if (inner.t === 'VOICE_STATE_UPDATE' && inner.d.channel_id) { state = inner; wrap = outer; }
		});
	});
	await screens['voice/two-people'](p, {m}); await screens['voice/left'](p, {}); // the sound setup and the first join are not measured
	await p.reload(); await p.waitForTimeout(4000); await screens['voice/two-people'](p, {m}); await screens['voice/left'](p, {});
	const cdp = await p.context().newCDPSession(p); await cdp.send('Performance.enable', {timeDomain: 'threadTicks'});
	const metric = async n => (await cdp.send('Performance.getMetrics')).metrics.find(x => x.name === n).value, work = async () => await metric('TaskDuration') * 1000;
	const memory = async () => {
		await p.waitForTimeout(1500); for (let i = 0; i < 3; i++) await cdp.send('HeapProfiler.collectGarbage');
		const h = await cdp.send('Runtime.getHeapUsage');
		// The memory of the Rust program is not part of the script heap.
		const {result: {objectId: prototypeObjectId}} = await cdp.send('Runtime.evaluate', {expression: 'WebAssembly.Memory.prototype', objectGroup: 'm'}), {objects} = await cdp.send('Runtime.queryObjects', {prototypeObjectId, objectGroup: 'm'});
		const {result: {value: wasm}} = await cdp.send('Runtime.callFunctionOn', {objectId: objects.objectId, returnByValue: true, functionDeclaration: 'function () { return this.reduce((n, m) => n + m.buffer.byteLength, 0); }'});
		await cdp.send('Runtime.releaseObjectGroup', {objectGroup: 'm'});
		return {wasm: round(wasm / 1e6, 1), script: round(h.usedSize / 1e6, 1), buffers: round(h.backingStorageSize / 1e6, 1), embedder: round(h.embedderHeapUsedSize / 1e6, 1), nodes: await metric('Nodes')};
	};
	const join = () => p.evaluate(([from, tile]) => new Promise((done, fail) => {
		const el = [...document.querySelectorAll(from)].find(e => e.getClientRects().length), b = el.getBoundingClientRect(), out = {};
		const at = {bubbles: true, cancelable: true, button: 0, clientX: b.x + b.width / 2, clientY: b.y + b.height / 2}, hit = document.elementFromPoint(at.clientX, at.clientY), begin = performance.now();
		for (const t of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) hit.dispatchEvent(new (t[0] === 'p' ? PointerEvent : MouseEvent)(t, at));
		const painted = f => requestAnimationFrame(() => { const c = new MessageChannel(); c.port1.onmessage = f; c.port2.postMessage(0); });
		const look = () => {
			if (!out.asked && document.querySelector(tile)) { out.asked = 1; painted(() => { out.view = performance.now() - begin; }); }
			if (out.view && document.querySelector('[data-flx^="voice.voice-connection-status"]')?.innerText.includes('In voice chat')) return painted(() => done({...out, connected: performance.now() - begin}));
			performance.now() - begin > 15000 ? fail(new Error('no call after 15 s')) : setTimeout(look, 4);
		}; look();
	}), [LOUNGE, TILE]);
	// waitForSelector would keep each element it found, and with it the whole page of that moment.
	const there = () => p.waitForFunction(q => !!document.querySelector(q), LIST);
	const leave = async () => { await p.locator(LEAVE).first().click({force: true}); await p.locator(LEAVE).waitFor({state: 'detached'}); await p.locator(GENERAL).click({force: true}); await there(); await p.waitForTimeout(700); };
	const view = [], connected = [], cost = [];
	await p.locator(GENERAL).click({force: true}); await there(); await p.waitForTimeout(700);
	const once = async () => { const a = await work(), t = await join(); await p.waitForTimeout(1200); view.push(t.view); connected.push(t.connected); cost.push(await work() - a); await leave(); };
	await once(); const first = await memory(); for (let i = 0; i < 10; i++) await once(); const last = await memory();
	// Four people. The core tells the page who speaks each time that changes.
	await join(); await p.waitForTimeout(1500);
	for (const [i, n] of Object.keys(users).filter(n => n !== 'Alex' && n !== 'Mira').slice(0, 2).entries())
		made.push({...state.d, user_id: users[n], connection_id: `made-${i}`, session_id: `made-${i}`});
	for (const d of made) tell({...wrap, text: JSON.stringify({...state, d})});
	await p.waitForFunction(t => document.querySelectorAll(t).length === 4, TILE, {timeout: 5000}); await p.waitForTimeout(1500);
	const people = [...new Set(['Alex', 'Mira', ...Object.keys(users)])].slice(0, 4).map(n => users[n]), seconds = +arg('seconds', 10);
	const speaking = who => tell({kind: 'deliver', value: {kind: 'event', topic: 'call', value: {type: 'speaking', users: who}}});
	const rings = () => p.evaluate(t => [...document.querySelectorAll(t)].map(e => (e.closest('[class*=peaking]') ?? e.querySelector('[class*=peaking]')) ? 1 : 0).join(''), TILE), seen = new Set();
	let a = await work(); await p.waitForTimeout(seconds * 1000); const quiet = (await work() - a) / seconds;
	a = await work(); const begin = Date.now();
	for (let i = 0; Date.now() - begin < seconds * 1000; i++) { speaking(people.filter((_, k) => (i + k) % 4 < 2)); await p.waitForTimeout(250); }
	const loud = (await work() - a) / ((Date.now() - begin) / 1000);
	for (let i = 0; i < 4; i++) { speaking(people.filter((_, k) => (i + k) % 4 < 2)); await p.waitForTimeout(400); seen.add(await rings()); } // did they show?
	console.log(JSON.stringify({view: round(mid(view)), connected: round(mid(connected)), work: round(mid(cost)), quiet: round(quiet, 1), speaking: round(loud, 1), rings: [...seen], memory: {first, last}}));
	await screens['voice/left'](p, {m}); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
