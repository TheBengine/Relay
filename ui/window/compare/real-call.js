// A call as real as it gets without a PC: two Relay programs with a real video server between them, imitated microphones,
// loudspeakers, cameras and screens, and both windows driven by hand. Started by scripts/real-call.sh.
//   node compare/real-call.js --port 55200 --out <folder> [--only <step>[,<step>]]
// Every step keeps what both windows show (facts.json, a picture of each) and what came out of both loudspeakers.
const {open} = require('./rig/lib.js'), {screens: S, helpers: h} = require('./screens.js'), {execSync} = require('child_process'), fs = require('fs');
const {flx, wait, clean, home, guild, item, right, pick, openDm, settings} = h;
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const PORT = +arg('port'), OUT = arg('out'), ONLY = arg('only', '').split(','), REAL = process.env.REAL_DIR;
const COLOURS = {'alex camera 1': [200, 40, 40], 'alex camera 2': [40, 200, 40], 'mira camera 1': [200, 40, 200], 'mira camera 2': [40, 200, 200], 'alex screen 1': [30, 60, 180], 'alex screen 2': [200, 160, 40], 'alex drawing': [160, 40, 180], 'mira screen 1': [30, 60, 100], 'mira screen 2': [200, 160, 200], 'mira drawing': [160, 40, 100]};
const nearest = c => { const [n, d] = Object.entries(COLOURS).map(([n, k]) => [n, Math.hypot(...k.map((v, i) => v - c[i]))]).sort((a, b) => a[1] - b[1])[0]; return d < 35 ? n : 'rgb ' + c.join(); };

// Relay hands pictures over in WebView2's shared memory; here they come inline (rig/real/imitated-devices.patch) and are
// put into such buffers again, so the window runs the way it does on Windows.
const SHARED = () => {
	const all = new EventTarget(), slots = new Map(), Own = window.WebSocket; window.chrome = window.chrome || {}; window.chrome.webview = all; window.__frames = {}; window.__order = [];
	const note = t => { window.__order.push(Math.round(performance.now()) + ' ' + t); if (window.__order.length > 60) window.__order.shift(); };
	const through = data => {
		if (typeof data !== 'string') return data;
		if (data.length < 5000 && !data.includes('"type":"frame"')) { // Relay forgets its buffers when a picture ends
			if (data.includes('"camera":') || data.includes('"stream"')) { const v = JSON.parse(data).value?.value; if (v?.type === 'stream') note(`${v.stream.slice(-9)} active ${v.active}`); if (v?.type === 'state') note(`state camera ${v.camera} sharing ${v.sharing}`); }
			if (data.includes('"stream"') && data.includes('"active":false')) { const v = JSON.parse(data).value?.value; if (v?.type === 'stream') for (const k of [...slots.keys()]) if (k.startsWith(v.stream)) slots.delete(k); }
			return data;
		}
		if (!data.includes('"data"')) return data;
		const m = JSON.parse(data), v = m.value?.value; if (v?.type !== 'frame' || !v.data) return data;
		const text = atob(v.data), key = v.stream + v.slot; delete v.data; window.__frames[v.stream] = (window.__frames[v.stream] || 0) + 1; const size = `${v.width}x${v.height}`; if ((window.__sizes ||= {})[v.stream] !== size) { window.__sizes[v.stream] = size; note(`${v.stream.slice(-9)} pictures ${size}`); }
		let b = slots.get(key); const fresh = !b || b.byteLength < text.length; if (fresh) slots.set(key, b = new ArrayBuffer(text.length));
		const bytes = new Uint8Array(b); for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
		if (fresh) { note(`${key.slice(-10)} buffer ${v.width}x${v.height}`); const e = new Event('sharedbufferreceived'); e.additionalData = {stream: v.stream, slot: v.slot}; e.getBuffer = () => b; all.dispatchEvent(e); }
		return JSON.stringify(m);
	};
	window.WebSocket = class extends Own {
		addEventListener(t, f, o) { if (t !== 'message') return super.addEventListener(t, f, o); super.addEventListener(t, e => { const d = through(e.data), n = d === e.data ? e : new MessageEvent('message', {data: d}); typeof f === 'function' ? f.call(this, n) : f.handleEvent(n); }, o); }
		set onmessage(f) { this.addEventListener('message', f); }
	};
};
const LOOK = async () => {
	const tiles = [...document.querySelectorAll('[data-flx$="tile-click"]')].filter(e => e.getClientRects().length), pixel = v => { const c = new OffscreenCanvas(32, 18), x = c.getContext('2d'); x.drawImage(v, 0, 0, 32, 18); const d = [...x.getImageData(0, 0, 32, 18).data], p = i => d.slice(i * 4, i * 4 + 3); return {at: p(32 * 16 + 16), all: d.join()}; };
	const videos = [...document.querySelectorAll('video')].filter(v => v.getClientRects().length && v.videoWidth), one = videos.map(pixel); await new Promise(r => setTimeout(r, 450)); const two = videos.map(pixel);
	const film = e => videos.map((v, i) => e.contains(v) && {size: v.videoWidth + 'x' + v.videoHeight, colour: two[i].at, moves: one[i].all !== two[i].all}).filter(Boolean)[0];
	const shown = q => [...document.querySelectorAll(q)].filter(e => e.getClientRects().length);
	return {tiles: tiles.map(e => ({who: (e.getAttribute('aria-label') || (e.innerText ?? '').trim().split('\n').pop()), source: e.dataset.source, muted: e.dataset.lkAudioMuted, words: (e.innerText ?? '').trim().replace(/\s*\n\s*/g, ' | '), film: film(e)})),
		loose: videos.filter(v => !tiles.some(t => t.contains(v))).map(film), panel: shown('[data-flx^="voice.voice-connection-status"]').map(e => (e.innerText ?? '').trim()).sort((a, b) => b.length - a.length)[0]?.replace(/\s*\n\s*/g, ' | '),
		list: shown('[data-flx*="voice-participant-item"]').map(e => [(e.innerText ?? '').trim(), ...[...e.querySelectorAll('[aria-label]')].map(x => x.getAttribute('aria-label'))].join(' ')).filter((t, i, a) => t && a.indexOf(t) === i),
		bar: shown('[data-flx^="voice.voice-control-bar"][aria-label], [data-flx^="app.user-area"][aria-label]').map(e => e.getAttribute('aria-label')).filter((t, i, a) => a.indexOf(t) === i),
		told: shown('[role=alert],[role=status],[data-flx^="ui.toast"],[role=dialog]').map(e => (e.innerText ?? '').trim().replace(/\s*\n\s*/g, ' | ').slice(0, 200)).filter((t, i, a) => t && a.indexOf(t) === i)};
};
// Which tiles had a speaking ring in the last seconds, and how much of the time.
const RINGS = () => { window.__rings = {}; let n = 0; clearInterval(window.__ringing); window.__ringing = setInterval(() => { n++; for (const e of document.querySelectorAll('[data-flx$="tile-click"]')) if (e.getClientRects().length && e.dataset.source !== 'screen_share') { const k = e.getAttribute('aria-label') || (e.innerText ?? '').trim().split('\n').pop(); const r = window.__rings[k] ||= {on: 0}; if ((e.dataset.speaking === 'true' || e.dataset.lkSpeaking === 'true')) r.on++; r.share = +(r.on / n).toFixed(2); } }, 50); };

(async () => {
	fs.mkdirSync(OUT, {recursive: true}); const sound = await require('./rig/real/sound.js').start(REAL);
	execSync(process.env.REAL_UP, {stdio: 'inherit'});
	const p = await open('Alex', PORT + 1, {nologin: true}), m = await open('Mira', PORT + 2, {nologin: true}), w = {alex: p, mira: m}, results = {}, x = {m};
	for (const [n, q] of Object.entries(w)) { await q.context().addInitScript(SHARED); q.setDefaultTimeout(8000); await q.reload(); await require('./rig/lib.js').login(q, n === 'alex' ? 'Alex' : 'Mira'); }
	for (const q of [p, m]) await S['start/encryption-accepted'](q, x).catch(() => {});
	const both = f => Promise.all([f(p, 'alex'), f(m, 'mira')]);
	const bar = (q, n) => q.locator('[data-flx^="voice.voice-control-bar"]:visible').and(q.getByRole('button', {name: n, exact: true})).first();
	const press = async (q, n) => { for (let i = 0; i < 4 && !(i && await bar(q, n).count()); i++) { await q.mouse.move(700 + i * 40, 600); await wait(q, 150); await q.mouse.move(905, 800 + i * 10, {steps: 4}); await wait(q, 500); } await bar(q, n).click({timeout: 4000}); await wait(q, 900); };
	const tile = (q, who, source) => q.locator(`[data-flx$="tile-click"]:visible${source ? `[data-source="${source}"]` : ''}`).filter({hasText: who}).or(q.getByRole('button', {name: who}).and(q.locator(`[data-flx$="tile-click"]${source ? `[data-source="${source}"]` : ''}`))).first();
	const leave = async q => { await clean(q); const b = q.getByRole('button', {name: 'Disconnect', exact: true}).locator('visible=true').first(); if (await b.count()) await b.click(); await wait(q, 1500); };
	const share = async (q, tab, name) => { await flx(q, 'relay.share-picker.root').waitFor(); await q.getByRole('tab', {name: tab}).click(); await wait(q, 700); await q.locator('[data-flx="voice.screen-share-picker-modal.card.button"]:visible').filter({hasText: name}).first().click(); await wait(q, 500); const go = flx(q, 'relay.share-picker.go-live'); if (await go.count()) await go.click({timeout: 1500}).catch(() => {}); await wait(q, 3500); }; // the choice may have started it already
	const watch = async q => { const b = q.getByRole('button', {name: 'Watch stream'}).locator('visible=true').first(); if (await b.count()) await b.click(); await wait(q, 3000); };
	const device = async (q, menu, name) => { await press(q, menu); const top = q.locator('[role=menu]:visible').first(); await top.locator('[role^=menuitem]').filter({hasText: /^(Input device|Output device|Camera|Microphone|Speaker)/}).first().hover(); await wait(q, 800); await q.locator('[role=menuitemradio]:visible').filter({hasText: name}).first().click(); await wait(q, 700); await q.keyboard.press('Escape'); await wait(q, 300); await q.keyboard.press('Escape'); await wait(q, 1000); };
	const step = async (name, act, seconds = 5) => {
		if (!ONLY.some(part => name.includes(part))) return; const r = results[name] = {};
		try { await act(); } catch (e) { r.failed = String(e.message).split('\n').slice(0, 3).join(' '); await both(q => q.locator('[role=menu]:visible').count().then(n => n && clean(q)).catch(() => {})); }
		await both(q => q.evaluate(RINGS).catch(() => {})); await wait(p, seconds * 1000 + 700);
		await both(async (q, n) => { const f = r[n] = await q.evaluate(LOOK).catch(e => ({gone: String(e.message).slice(0, 200)})); for (const t of [...f.tiles ?? [], ...(f.loose ?? []).map(film => ({film}))]) if (t.film?.colour) t.film.colour = nearest(t.film.colour); f.rings = await q.evaluate(() => Object.fromEntries(Object.entries(window.__rings).map(([k, v]) => [k, v.share]))).catch(() => null);
			f.hears = sound.heard(n + '_spk1', seconds); const other = sound.heard(n + '_spk2', seconds); if (other.who !== 'silence') f.hearsOnSecond = other; });
		await both((q, n) => q.screenshot({path: `${OUT}/${String(Object.keys(results).length).padStart(2, 0)}-${name}-${n}.png`}).catch(() => {}));
		r.problems = Object.fromEntries(await both(async (q, n) => [n, q.log.splice(0).filter(e => e.k !== 'slow' && !/404|unload is not allowed/.test(e.t)).map(e => e.k + ' ' + e.t.slice(0, 200))]));
		const say = n => { const f = r[n]; return `${n}: hears ${f.hears?.who} ${f.hears?.db}dB ${f.hears?.like}${f.hearsOnSecond ? ' second:' + f.hearsOnSecond.who : ''}; rings ${JSON.stringify(f.rings)}; ${(f.tiles ?? []).map(t => `[${t.who} ${t.source}${t.muted === 'true' ? ' muted' : ''}${t.film ? ` ${t.film.size} ${t.film.colour}${t.film.moves ? '' : ' STILL'}` : ''}${/screen/.test(t.source) ? ' «' + t.words + '»' : ''}]`).join('')}${f.loose?.length ? ' loose ' + JSON.stringify(f.loose) : ''} ${f.told?.length ? 'told ' + JSON.stringify(f.told) : ''}`; };
		console.log(`# ${name}${r.failed ? ' FAILED ' + r.failed : ''}\n  ${say('alex')}\n  ${say('mira')}${Object.values(r.problems).flat().length ? '\n  problems ' + JSON.stringify(r.problems) : ''}`); fs.writeFileSync(OUT + '/facts.json', JSON.stringify(results, null, 1));
	};
	const steps = require('./steps-real-call.js')({LOOK, p, m, both, bar, press, tile, leave, share, watch, device, sound, results, x, PORT, wait, S, h});
	for (const [name, act, seconds] of steps) await step(name, act, seconds);
	sound.stop(); process.exit();
})().catch(e => { console.log(e); process.exit(1); });
