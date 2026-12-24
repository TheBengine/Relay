// Random use of the window, to find what makes it stop:
//   node compare/random.js --base http://127.0.0.1:53101 --mira http://127.0.0.1:53102 --seed 1 --steps 3000 --out <folder>
// Two people click, type, right-click, press keys, scroll and go back and forth against the server of compare/rig.
// The seed decides every step. After a panic, an uncaught error, an error in the console or an empty page the steps
// before it are written to <out>/<seed>-<n>.json with a picture, the page is loaded again and the use goes on.
// --stop ends at the first one. --replay <file> does the steps of such a file again (--last <n>: only the last n).
// Ends with 1 if something was found. A fresh rig (RIG_MIRA=<the same web folder> rig/up.sh <web folder>) for every run, or the same seed goes elsewhere.
const fs = require('fs'), path = require('path');
const lib = require('./rig/lib.js');
const {screens} = require('./screens.js');
const arg = (name, other) => { const at = process.argv.indexOf('--' + name); return at < 0 ? other : process.argv[at + 1]; };
const seed = +arg('seed', 1), steps = +arg('steps', 2000), minutes = +arg('minutes', 1000), out = arg('out', '/tmp/random');
const ports = [arg('base', 'http://127.0.0.1:53101'), arg('mira', 'http://127.0.0.1:53102')].map((url) => +new URL(url).port);
let state = seed * 7919 % 2147483647 || 1;
const random = (below) => (state = state * 48271 % 2147483647) % below;
const one = (list) => list[random(list.length)];

// What would end the use: signing out, and giving up the community, the account or the server.
const LEAVE_ALONE = /log ?out|sign ?out|sign-in|delete (community|account|server)|leave (community|server)|transfer|disable account|reset (app|all|local)|clear (all )?(app|local) data|another server|switch (account|server)|add (an )?account|ban |kick|quit|remove (this )?(server|host)|reload|restart/i;
// Said by the browser about an answer of the server or a picture, not by the window.
const EXPECTED = /Failed to load resource|net::ERR|WebSocket connection|preloaded using link preload|nothing fills|Permissions policy violation|could not use the clipboard|could not fetch a file to save|is not focusable|Failed to copy image to clipboard: Error: Unexpected response status 404|Failed to read or decode ClipboardItemData|^%c/; // %c: the window's own log of an answer it dealt with
const KEYS = ['Escape', 'Escape', 'Enter', 'Tab', 'Shift+Tab', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End', 'PageUp', 'PageDown',
	'Backspace', 'Delete', 'Space', 'Control+a', 'Control+z', 'Control+Shift+z', 'Control+b', 'Control+i', 'Control+k', 'Control+f', 'Control+/', 'Control+,',
	'Control+Shift+m', 'Control+e', 'Control+g', 'Control+s', 'Control+p', 'Control+u', 'Alt+ArrowUp', 'Alt+ArrowDown', 'Alt+Shift+ArrowDown', 'Control+Alt+ArrowDown',
	'Control+ArrowUp', 'Shift+Enter', 'Control+Shift+n', 'Control+Enter', 'Shift+ArrowLeft', 'Shift+Home', 'Control+c', 'Control+x', 'Control+v', 'F6', 'Shift+Escape'];
const TEXTS = ['hello', 'a', '@Mi', '@', ':smi', ':', '#gen', '#', '/', '/ti', '**bold** and *more*', '||hidden||', '```js\nlet a = 1;\n```', '> said', 'https://example.com/a?b=1',
	'🎉👨‍👩‍👧', 'æøå', '\n', ' ', '1', '99999999999', '-1', '#ff0000', '<@1>', '<:a:1>', '[text](https://example.com)', '- one\n- two', '# Big', 'מזל טוב', 'x'.repeat(300), 's/hello/bye', '+:tada:', '\\', '"', '`'];
const SIZES = [[1440, 900], [1440, 900], [1100, 700], [800, 600], [1920, 1080]];

/** What can be pressed now, nearest layer first, each with a name that finds it again. */
const targets = (page, kind) => page.evaluate(({kind, deny}) => {
	const wanted = kind === 'field' ? 'input:not([type=checkbox]):not([type=radio]):not([type=range]),textarea,[contenteditable=true]'
		: kind === 'any' ? '[data-flx]' : 'button,a,[role=button],[role^=menuitem],[role=tab],[role=option],[role=switch],[role=radio],[role=checkbox],[role=link],[role=listitem],[role=treeitem],[role=slider],input,select,summary,[tabindex="0"],img,[role=article]';
	const no = new RegExp(deny, 'i'), found = [], seen = {};
	for (const element of document.querySelectorAll(wanted)) {
		const flx = element.getAttribute('data-flx') ?? element.tagName.toLowerCase();
		const nth = seen[flx] = (seen[flx] ?? -1) + 1;
		const box = element.getBoundingClientRect();
		if (box.width < 3 || box.height < 3) continue;
		const x = box.x + box.width / 2, y = box.y + box.height / 2;
		if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) continue;
		const top = document.elementFromPoint(x, y);
		if (!top || !(element.contains(top) || top.contains(element))) continue;
		const text = (element.getAttribute('aria-label') ?? element.innerText ?? '').slice(0, 60);
		const href = element.closest('a')?.href;
		if (no.test(text) || no.test(flx.replaceAll('-', ' ')) || href && !href.startsWith(location.origin)) continue;
		found.push({flx, nth, x: Math.round(x), y: Math.round(y), text});
	}
	return found;
}, {kind, deny: LEAVE_ALONE.source});

const used = new Map(), times = (at) => used.get(at.key) ?? 0;
/** Places that random clicks seldom reach: the screens that are compared, but not those of signing in, nor the one that makes up drag events. */
const PLACES = Object.keys(screens).filter((name) => !/^start\/|sign|logout|account-switch|^composer\/dropped$/.test(name));
/** Of six the one used least, so that rare corners get their turn. */
async function pick(page, kind) {
	const list = await targets(page, kind);
	if (!list.length) return null;
	const some = Array.from({length: 6}, () => one(list));
	// The rows of a menu have one name in common, so their words count too.
	for (const at of some) at.key = kind === 'press' ? `${at.flx} ${at.text.replace(/\d+/g, '').slice(0, 20)}` : at.flx;
	const {key, ...chosen} = some.reduce((a, b) => times(b) < times(a) ? b : a);
	used.set(key, (used.get(key) ?? 0) + 1);
	return chosen;
}

const places = new Set();
async function next(page) {
	const roll = random(100), on = async (kind, act, more) => { const at = await pick(page, kind); return at && {act, ...at, ...more}; };
	if (roll < 3) { const name = one(PLACES); return {act: 'screen', name}; }
	if (roll < 46) return on('press', 'click');
	if (roll < 56) return on('any', 'menu');
	if (roll < 60) return on('press', 'hover');
	if (roll < 62) return on('any', 'double');
	if (roll < 64) { const from = await pick(page, 'any'), to = await pick(page, 'any'); return from && to && {act: 'drag', ...from, to: [to.x, to.y]}; }
	if (roll < 73) return on('field', 'type', {text: one(TEXTS), enter: random(3) === 0});
	if (roll < 76) return {act: 'type here', text: one(TEXTS)};
	if (roll < 90) return {act: 'key', key: one(KEYS)};
	if (roll < 93) return on('any', 'wheel', {by: one([-3000, -400, 400, 3000])});
	if (roll < 95) return {act: 'back'};
	if (roll < 96) return {act: 'forward'};
	if (roll < 97) return {act: 'size', size: one(SIZES)};
	if (roll < 98) return {act: 'fast', keys: Array.from({length: 6}, () => one(KEYS))};
	const list = [...places];
	return list.length ? {act: 'go', to: one(list)} : {act: 'back'};
}

/** Where a kept step's element is now. */
const again = (page, step) => page.evaluate(({flx, nth, x, y}) => {
	const element = document.querySelectorAll(`[data-flx="${CSS.escape(flx)}"]`)[nth] ?? (flx.includes('.') ? null : document.querySelectorAll(flx)[nth]);
	const box = element?.getBoundingClientRect();
	return box?.width ? [box.x + box.width / 2, box.y + box.height / 2] : [x, y];
}, step);

async function act(page, step, replay, others) {
	// A screen that cannot be reached from here is no fault.
	if (step.act === 'screen') return Promise.race([screens[step.name](page, others).catch(() => {}), page.waitForTimeout(30000)]);
	const [x, y] = replay && step.flx ? await again(page, step) : [step.x, step.y];
	const {mouse, keyboard} = page;
	switch (step.act) {
		case 'click': return mouse.click(x, y);
		case 'menu': return mouse.click(x, y, {button: 'right'});
		case 'hover': await mouse.move(x, y); return page.waitForTimeout(350);
		case 'double': return mouse.dblclick(x, y);
		case 'drag': await mouse.move(x, y); await mouse.down(); await mouse.move(...step.to, {steps: 6}); return mouse.up();
		case 'type': await mouse.click(x, y); await keyboard.type(step.text); return step.enter && keyboard.press('Enter');
		case 'type here': return keyboard.type(step.text);
		case 'key': return keyboard.press(step.key);
		case 'fast': for (const key of step.keys) await keyboard.press(key); return;
		case 'wheel': await mouse.move(x, y); return mouse.wheel(0, step.by);
		case 'back': return page.evaluate(() => history.back());
		case 'forward': return page.evaluate(() => history.forward());
		case 'size': return page.setViewportSize({width: step.size[0], height: step.size[1]}).catch(() => {});
		case 'go': return page.evaluate((to) => { history.pushState(null, '', to); dispatchEvent(new PopStateEvent('popstate')); }, step.to);
	}
}

const limit = (work, ms, what) => { let timer; return Promise.race([work, new Promise((_, no) => { timer = setTimeout(() => no(Error(what)), ms); })]).finally(() => clearTimeout(timer)); };

(async () => {
	fs.mkdirSync(out, {recursive: true});
	const people = [];
	for (const [n, name] of ['Alex', 'Mira'].entries()) {
		const page = await lib.open(name, ports[n], {len: 4000});
		page.setDefaultTimeout(2500);
		const person = {name, page, errors: []};
		page.on('console', (m) => m.type() === 'error' && !EXPECTED.test(m.text()) && person.errors.push(m.text()));
		page.on('pageerror', (e) => person.errors.push('uncaught: ' + (e.stack || e.message)));
		page.on('dialog', (d) => d.accept().catch(() => {}));
		page.on('popup', (p) => p.close().catch(() => {}));
		page.on('filechooser', (c) => c.setFiles({name: 'random.txt', mimeType: 'text/plain', buffer: Buffer.from('some text')}).catch(() => {}));
		people.push(person);
	}
	const load = async (person) => {
		await person.page.goto(`http://127.0.0.1:${ports[people.indexOf(person)]}/`, {timeout: 30000});
		await person.page.waitForTimeout(1500);
		if (!new URL(person.page.url()).pathname.startsWith('/channels')) await lib.login(person.page, person.name);
		person.errors.length = 0;
	};
	const done = [], kinds = new Map();
	const wrong = async (person) => {
		const {page, errors} = person;
		if (page.isClosed()) return 'the page is gone';
		if (errors.length) { await page.waitForTimeout(100); return errors.splice(0).join('\n'); }
		const look = () => page.evaluate(() => document.querySelector('[data-flx^="app.error-fallback"]') ? 'the error page' : document.body.innerText.trim() ? '' : 'an empty page').catch(() => 'an empty page');
		let seen = await look();
		// Going back may load the page anew, which takes a moment.
		for (let n = 0; n < 20 && seen === 'an empty page'; n++) { await page.waitForTimeout(250); seen = await look(); }
		return seen;
	};
	const report = async (person, what) => {
		// The same fault has other numbers in it each time.
		const kind = what.replace(/\d{5,}|0x[0-9a-f]+|"[^"]{0,80}"/g, '#').split('\n')[0].slice(0, 220), known = kinds.get(kind);
		kinds.set(kind, (known ?? 0) + 1);
		if (known) return;
		const file = path.join(out, `${seed}-${kinds.size}`);
		await person.page.screenshot({path: file + '.png'}).catch(() => {});
		fs.writeFileSync(file + '.json', JSON.stringify({seed, step: done.length, who: person.name, url: person.page.url(), what, steps: done}, null, '\t'));
		console.log(`FOUND ${file}.json  step ${done.length}, ${person.name}, ${new URL(person.page.url()).pathname}\n${what.slice(0, 1500)}\n  after: ${done.slice(-4).map((s) => JSON.stringify(s)).join('\n         ')}`);
	};
	const file = arg('replay'), kept = file && JSON.parse(fs.readFileSync(file)).steps.slice(-+arg('last', 1e9));
	const end = Date.now() + minutes * 60000, total = kept ? kept.length : steps;
	people.forEach((person) => { person.errors.length = 0; });
	for (let n = 0; n < total && Date.now() < end; n++) {
		const person = kept ? people.find((p) => p.name === kept[n].who) : people[random(2)], {page} = person;
		let what = '';
		try {
			const step = kept ? kept[n] : await limit(next(page), 10000, 'the window does not answer');
			if (!step) { await page.keyboard.press('Escape'); continue; }
			done.push({who: person.name, ...step});
			await limit(act(page, step, !!kept, {m: people.find((p) => p !== person).page}), 40000, 'the window does not answer');
			await page.waitForTimeout(random(5) ? 60 : 500);
			const at = new URL(page.url());
			if (at.pathname.startsWith('/channels/')) places.add(at.pathname);
			what = await limit(wrong(person), 10000, 'the window does not answer');
			// Back, past the first page.
			if (what === 'an empty page' && !page.url().startsWith('http')) { what = ''; await load(person); }
			if (!what && page.url().includes('/login')) { console.log(`signed out at step ${done.length}`); await load(person); }
		} catch (e) { what = /does not answer/.test(e.message) ? e.message : /navigation|context was destroyed/.test(e.message) ? '' : e.message; }
		if (what) {
			await report(person, what);
			if (process.argv.includes('--stop')) break;
			if (page.isClosed()) break;
			await load(person).catch((e) => console.log('not loaded again: ' + e.message.split('\n')[0]));
			done.push({who: person.name, act: 'loaded again'});
		}
		if (n % 500 === 499) console.log(`${n + 1} steps, ${used.size} different things used, ${kinds.size} kinds of faults`);
	}
	console.log(`seed ${seed}: ${done.length} steps, ${used.size} different things used`);
	for (const [kind, times] of kinds) console.log(`${times} × ${kind}`);
	fs.writeFileSync(path.join(out, `${seed}-used.json`), JSON.stringify([...used].sort((a, b) => b[1] - a[1])));
	process.exit(kinds.size ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(2); });
