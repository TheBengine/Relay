// What is expected stands in scrolling.json and was written by the original
// Scroller.tsx, ScrollManager.ts... in this browser: `ORACLE=<bundle>` runs the
// same scripts against a page made from the source and saves what it saw.
import fs from 'node:fs'; import path from 'node:path';
import {test, is, page, log, oracle} from './harness.mjs';
const assets = path.join(process.env.RW_HOME ?? '/tmp/rw/kit', 'web/assets');
const sheet = fs.readdirSync(assets).filter(f => f.endsWith('.css')).find(f => fs.readFileSync(path.join(assets, f), 'utf8').includes('module__scrollerWrap'));
if (process.env.ORACLE) await page.route('**/ui_base_tests.js', r => r.fulfill({path: process.env.ORACLE, contentType: 'text/javascript'}));
if (process.env.ORACLE) { await page.reload(); await page.evaluate(async () => { window.t = await import('/ui_base_tests.js'); }); }
const styles = () => page.evaluate(async href => { if (document.querySelector('link')) return; document.body.style.margin = 0; document.documentElement.classList.add('window-focused');
	const link = Object.assign(document.createElement('link'), {rel: 'stylesheet', href}); document.head.append(link); await new Promise(r => link.onload = link.onerror = r); }, `/web/assets/${sheet}`);
await styles();
const file = new URL('./scrolling.json', `file://${process.cwd()}/crates/ui-base-tests/run/`), known = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file)) : {};
/** Runs the steps, each `[name, action]`, and compares what `see` answers after each. */
const same = async (name, steps, see) => { const seen = {}; for (const [step, act] of steps) { await act(); seen[step] = await see(); }
	if (process.env.ORACLE) { known[name] = seen; fs.writeFileSync(file, JSON.stringify(known, null, '\t') + '\n'); return; }
	const wrong = Object.keys(seen).filter(step => JSON.stringify(seen[step]) !== JSON.stringify(known[name]?.[step])); if (wrong.length) throw Error(wrong.slice(0, 6).map(step => `${step}\n     got  ${seen[step]}\n     want ${known[name]?.[step]}`).join('\n     ')); };
const wait = ms => page.waitForTimeout(ms);
const frames = (n = 2) => page.evaluate(async n => { while (n--) await new Promise(requestAnimationFrame); }, n);
const cmd = detail => page.evaluate(detail => { dispatchEvent(new CustomEvent('cmd', {detail})); }, detail);
/** Position, thumb and whether the track shows. */
const look = () => page.evaluate(() => { const s = document.querySelector('.mine'), thumb = document.querySelector('[data-scroller-thumb]'), track = thumb?.parentElement;
	return [s.scrollTop || s.scrollLeft, thumb?.getAttribute('style') ?? '', track ? track.style.pointerEvents : 'none'].join(' | '); });
const markup = () => page.evaluate(() => document.querySelector('main > div').innerHTML.replace(/(<div id="row-).*?(<\/div>)(?=<\/div>)/s, 'ROWS').replace(/ class=""/g, ''));

const see = async () => `${await look()} ${await log()}`.trim();
const doing = c => [c, async () => { await cmd(c); await frames(3); }];
const mouse = page.mouse;

await test('scroller', async () => {
	await styles();
	await same('scroller', [
		['markup', async () => { await mouse.move(600, 600); await frames(3); }],
	], async () => [await markup(), await log()].join('\n'));
	await same('scroller moves', ['to 100', 'to 99999', 'to -5', 'forward', 'back', 'end', 'start', 'nearest 3', 'nearest 9', 'nearest 2', 'center 20', 'top 20', 'bottom 20', 'merge 40', 'rows 10', 'rows 3', 'estimate 900', 'to 77.5', 'rows 40'].map(doing), see);
	await same('scroller pointer', [
		['hover', async () => { await cmd('to 300'); await wait(1100); await mouse.move(150, 100); await frames(3); }],
		['wheel', async () => { await mouse.wheel(0, 120); await wait(300); }],
		['wheel on the track', async () => { await mouse.move(297, 180); await mouse.wheel(0, 50); await wait(300); }],
		['press the track', async () => { await mouse.down(); await frames(); await mouse.up(); await frames(); }],
		['take the thumb', async () => { await cmd('to 0'); await frames(3); await mouse.move(297, 10); await mouse.down(); await frames(); }],
		['drag it', async () => { await mouse.move(297, 60); await frames(3); }],
		['drag it out of the box', async () => { await mouse.move(600, 90); await frames(3); }],
		['drag it too far', async () => { await mouse.move(600, 690); await frames(3); }],
		['let go', async () => { await mouse.up(); await frames(3); }],
		['leave', async () => { await mouse.move(600, 600); await wait(1200); }],
	], async () => [await see(), await page.evaluate(() => document.body.getAttribute('style') + ' ' + document.querySelector('.mine').className)].join(' | '));
	await same('scroller keys', ['ArrowDown', 'a', 'End', ' '].flatMap(key => ['.mine', '.mine button'].map(on => [`${key} on ${on}`, () => page.locator(on).first().press(key)])), log);
});
await test('scroller glides', async () => {
	await styles(); await frames(3); await log();
	await same('scroller glides', [
		['to the end', async () => { await cmd('glide 9999'); await frames(4); }],
		['is there', () => wait(1500)],
		['another takes over', async () => { await cmd('glide 0'); await frames(5); await cmd('glide 500'); await wait(1500); }],
		['stopped', async () => { await cmd('glide 0'); await frames(3); await cmd('stop'); await wait(600); }],
		['wheel stops it', async () => { await cmd('to 1000'); await wait(100); await mouse.move(150, 100); await cmd('glide 0'); await frames(3); await mouse.wheel(0, 1); await wait(600); }],
	], async () => { const top = await page.evaluate(() => document.querySelector('.mine').scrollTop); return `${top === 0 ? 'start' : top >= 1000 ? 'end' : top === 500 ? 500 : 'between'} ${await log()}`; });
}, {page: 'scroller'});
await test('scroller-horizontal', async () => {
	await styles(); await mouse.move(600, 600); await frames(3);
	await same('scroller-horizontal markup', [['markup', () => frames()]], markup);
	await same('scroller-horizontal', [
		['wheel', async () => { await mouse.move(150, 20); await mouse.wheel(0, 120); await wait(300); }], doing('nearest 30'), doing('end'),
	], see);
});

await test('virtual list', async () => {
	await styles(); await mouse.move(600, 600); await frames(4);
	const step = (c, after = 4) => [c, async () => { await cmd(c); await frames(after); }];
	const settle = name => [name, () => wait(250)];
	await same('virtual list', [
		['at first', () => frames()], step('to 200'), settle('200 at rest'), step('to 3000'), settle('3000 at rest'), step('grow 45'), step('to 2900'), settle('2900 at rest'),
		step('to 2600'), settle('2600 at rest'), step('grow 2'), step('to 0'), settle('0 at rest'), step('to 99999'), settle('end at rest'), step('count 60'), settle('60 at rest'), step('count 90'), step('count 0'), step('count 5'),
		['wheel down', async () => { await cmd('count 200'); await cmd('to 0'); await wait(250); await mouse.move(150, 150); for (let i = 0; i < 12; i++) { await mouse.wheel(0, 250); await wait(30); } await wait(300); }],
		['wheel up', async () => { for (let i = 0; i < 12; i++) { await mouse.wheel(0, -200); await wait(30); } await wait(300); }],
	], () => page.evaluate(() => { const list = document.querySelector('#list'); return `${document.querySelector('.mine').scrollTop} ${list.style.height} ${[...list.children].map(row => `${row.dataset.index}:${row.style.transform.slice(11, -1)}`).join(' ')}`; }));
});

// The message column: the original manager in a frame beside the new one; both get the same messages and commands.
const E = 4194304n * 100000n, id = n => String(E + BigInt(n) * 4194304n), rows = (from, to, h = n => 40 + n * 37 % 90) => { const all = []; for (let n = from; n < to; n++) all.push({id: id(n), h: h(n)}); return all; };
await test('messages', async () => {
	await oracle('scrolling', {load: false}); await styles();
	const first = {channel: '5', messages: rows(100, 150), before: true};
	await page.evaluate(async ({model, href}) => {
		const frame = Object.assign(document.createElement('iframe'), {id: 'original', src: '/', style: 'position:fixed;left:400px;top:0;width:400px;height:700px;border:0'}); document.body.append(frame); await new Promise(r => frame.onload = r);
		const w = window.w = frame.contentWindow, d = w.document; d.body.style.margin = 0; d.documentElement.classList.add('window-focused'); const link = Object.assign(d.createElement('link'), {rel: 'stylesheet', href}); d.head.append(link); await new Promise(r => link.onload = r);
		await w.eval(`import('/oracle/scrolling.js').then(o => { window.o = o; })`); w.model = JSON.parse(model); w.o.show('messages', d.querySelector('main'));
		for (const x of [w, window]) x.addEventListener('focusin', e => { x.last = e.target; });
		t.scrolling_model(model); t.show('messages', document.querySelector('main'));
	}, {model: JSON.stringify(first), href: `/web/assets/${sheet}`});
	let model = first, ticket = 0; const seen = [];
	const send = detail => page.evaluate(detail => { for (const x of [w, window]) { x.last?.isConnected && x.last.focus({preventScroll: true}); x.dispatchEvent(new x.CustomEvent('cmd', {detail})); } }, detail);
	/** `about`: a height that changes in the middle of a glide is met at another pixel by each. */
	const like = (a, b, about) => { const [x, y] = [a, b].map(v => v.split(/(-?\d+)/)); return x.length === y.length && x.every((part, i) => part === y[i] || (about && Math.abs(part - y[i]) <= 2)); };
	const both = async (step, act, settle = 60, about = false) => { await act?.(); await wait(settle);
		const [want, got] = await page.evaluate(() => [[w, w.o, () => w.o.state()], [window, t, () => t.scrolling_state()]].map(([x, m, state]) => { const s = x.document.querySelector('.mine'), a = x.last;
			return `${s.scrollTop} of ${s.scrollHeight} | ${state()} | ${m.take_log()} | ${a?.dataset?.messageId ?? '-'}`; }));
		seen.push(`${step}: ${want}`); if (!like(want, got, about)) throw Error(`${step}\n     got  ${got}\n     want ${want}\n     after ${seen.slice(-4, -1).join('\n           ')}`); };
	const set = patch => { model = {...model, ...patch}; return send('model ' + JSON.stringify(model)); };
	const drop = {jump: undefined, highlight: false, landed: false, offset: 0, instant: false};
	const jump = async (name, patch, settle = 1900) => { await both(name, () => set({...drop, ticket: ++ticket, ...patch}), settle); await both(`${name}, target cleared`, () => set(drop), 300); };
	const at = n => both(`at ${n}`, () => send(`to ${n}`), 300);
	await both('opens at the end', () => {}, 300);
	await both('a message comes', () => set({messages: rows(100, 151)}));
	await both('it grows', () => send(`height ${id(150)} 300px`)); await both('one above grows', () => send(`height ${id(120)} 400px`));
	await at(3000); await both('grows above the view', () => send(`height ${id(101)} 250px`)); await both('grows below the view', () => send(`height ${id(149)} 250px`)); await both('shrinks above', () => send(`height ${id(101)} 20px`));
	await both('a message comes meanwhile', () => set({messages: rows(100, 152)}));
	await both('lower', () => set({height: 300})); await both('higher', () => set({height: 450})); await at(1500); await at(1000);
	await both('loads older', () => set({loading: true})); await both('older are here', () => set({loading: false, messages: rows(50, 152)}), 300);
	await at(900); await both('loads', () => set({loading: true})); await both('at the top while loading', () => send('to 100')); await both('the last older ones', () => set({loading: false, before: false, messages: rows(20, 152)}), 300); await both('settled', null, 300);
	await at(0); await both('nothing older', () => set({loading: true})); await both('load without news', () => set({loading: false}), 300);
	await both('to the end', () => send('bottom'), 300); await both('lower at the end', () => set({height: 380})); await both('higher at the end', () => set({height: 500})); await both('nearly at the end', async () => { const max = await page.evaluate(() => { const s = document.querySelector('.mine'); return s.scrollHeight - s.offsetHeight; }); await send(`to ${max - 40}`); }, 300);
	await both('a message comes nearly at the end', () => set({messages: rows(20, 153)})); await at(5000); await both('smoothly to the end', () => send('bottom smooth'), 1900);
	await at(2000); await both('sends', () => set({messages: rows(20, 154), sending: true})); await both('sent', () => set({sending: false})); await both('page back', () => send('back smooth'), 1900); await both('page forward', () => send('forward'), 300);
	await at(4000); await jump('jumps', {jump: id(30), highlight: true}); await jump('jumps at once', {jump: id(120), instant: true, highlight: true}); await jump('jumps beside', {jump: id(60), offset: 2}); await jump('jumps to one that is gone', {jump: String(BigInt(id(80)) + 5n), highlight: true}); await jump('to the start', {jump: '5', highlight: true});
	await jump('jumps far away', {jump: id(1025), messages: rows(1000, 1050), before: true, after: true}); await jump('jumps back', {jump: id(525), messages: rows(500, 550)});
	await both('loads newer', async () => { await send('to 99999'); }, 300); await both('newer loading', () => set({loading: true})); await both('newer are here', () => set({loading: false, messages: rows(500, 600)}), 300); await both('to the present', () => send('bottom')); await jump('present', {landed: true, messages: rows(2000, 2050), after: false});
	await jump('jump while loading', {jump: id(1500), loading: true}, 300); await jump('then there', {jump: id(1500), loading: false, messages: rows(1480, 1530), after: true, highlight: true});
	await both('jump and grow', async () => { await set({...drop, ticket: ++ticket, jump: id(1482)}); await wait(80); await send(`height ${id(1481)} 700px`); }, 1900, true); await at(1200); await both('jump called off', async () => { await set({...drop, ticket: ++ticket, jump: id(1525)}); await send('cancel'); }, 400); await both('nothing to call off', async () => { await set(drop); await send('cancel'); });
	await both('the wheel ends a jump', async () => { await set({...drop, ticket: ++ticket, jump: id(1525)}); await page.evaluate(() => { for (const x of [w, window]) x.document.querySelector('.mine').dispatchEvent(new x.WheelEvent('wheel', {bubbles: true, deltaY: 1})); }); }, 400, true); await set(drop); await at(1200);
	await both('return', async () => { await set({back: id(1490)}); await send('return'); }); await both('return from here', async () => { await set({at: id(1490)}); await send('return'); }); await both('no return', async () => { await set({back: undefined}); await send('return'); });
	await both('focus', () => send(`focus ${id(1510)}`)); await both('focus further', () => send(`focus ${id(1515)}`)); await both('grows with focus', () => send(`height ${id(1505)} 333px`)); await both('keyboard loads', async () => { await send('keyboard on'); await send('more after'); }); await both('keyboard loading', () => set({loading: true})); await both('keyboard loaded', () => set({loading: false, messages: rows(1480, 1580)}), 300); await send('keyboard off');
	await both('focus anchor', () => set({focus: id(1570)}), 300); await both('no focus anchor', () => set({focus: undefined}));
	await both('edits', async () => { await at(2500); await send('edit on'); await set({height: 420}); await send('edit off'); });
	const other = {...drop, channel: '6', messages: rows(100, 150), before: false, after: false, ready: true};
	await both('another channel', () => set(other), 400); await at(700); await both('back to the first', () => set({...drop, channel: '5', messages: rows(1480, 1580), before: true, after: true}), 400); await both('the other again', () => set(other), 400);
	await both('a channel that loads', () => set({channel: '8', ready: false, messages: [], before: true}), 300); await both('its messages', () => set({ready: true, messages: rows(100, 150)}), 300);
	await both('opens at unread', () => set({channel: '9', unread: id(120), messages: rows(100, 150)}), 400); await both('read', () => set({unread: undefined})); await both('opens at a jump', () => set({channel: '10', jump: id(110), ticket: ++ticket, highlight: true}), 400);
	await both('older kept back', () => set({...drop, channel: '11', deferred: 30}), 400); await at(1500); await both('they come', () => set({deferred: 0, messages: rows(70, 150)}), 300);
	await both('stored messages', () => set({channel: '12', messages: rows(100, 150), cached: true}), 300); await both('give way to new ones', () => set({cached: false, messages: rows(100, 165)}), 300);
	await both('empty', () => set({channel: '13', messages: [], before: false}), 300); await both('the first message', () => set({messages: rows(1, 2)})); await both('many', () => set({messages: rows(1, 30)}));
	for (const [name, x] of [['original', 550], ['new', 150]]) await mouse.move(x, 200).then(() => mouse.wheel(0, -900)); await both('wheel', null, 500);
	await jump('wheel into a jump', {before: false, messages: rows(1, 60), jump: id(5)}, 1500);
	await page.evaluate(() => { w.o.clear(); window.last = undefined; document.querySelector('#original').remove(); });
	if (process.env.SHOW) console.log(seen.join('\n'));
}, {page: false});
