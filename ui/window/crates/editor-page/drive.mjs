// Gives two text fields the same keys, clicks and calls and compares what they show after each step.
//   node drive.mjs <page A> [<page B>] [--seeds 1-40] [--steps 60] [--only <kind>] [--field search] [--coverage file]
// A page is a folder made by build.sh. With one page the steps are only run (and the coverage written).
import http from 'node:http'; import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module';
import {inside} from '../../scripts/inside.mjs';
const {chromium} = createRequire((process.env.NODE_PATH ?? '/opt/node22/lib/node_modules') + '/')('playwright');
const args = process.argv.slice(2), flag = (n, d) => { const i = args.indexOf('--' + n); return i < 0 ? d : args.splice(i, 2)[1]; };
const [from, to] = flag('seeds', '1-20').split('-').map(Number), steps = Number(flag('steps', '60')), only = flag('only'), field = flag('field'), coverage = flag('coverage'), jobs = Number(flag('jobs', '3')), show = flag('show');
const folders = args.map(f => path.resolve(f));
const types = {js: 'text/javascript', wasm: 'application/wasm', css: 'text/css'};
const page = `<!doctype html><link rel=stylesheet href=/page.css><main></main><script type=module src=/entry.js></script>`;
const servers = await Promise.all(folders.map(dir => new Promise(done => { const s = http.createServer((q, r) => { if (q.url === '/') { r.setHeader('content-type', 'text/html'); return r.end(page); }
	const f = q.url === '/page.css' ? path.join(import.meta.dirname, 'page.css') : inside(dir, q.url); r.setHeader('content-type', types[f.split('.').pop()] ?? 'text/plain'); fs.createReadStream(f).on('error', () => r.writeHead(404).end()).pipe(r); }).listen(0, '127.0.0.1', () => done(s)); })));

// What both pages must agree on.
const state = () => { const root = document.querySelector('[data-lexical-editor]'); if (!root) return 'no field';
	const place = (node, offset) => { if (!root.contains(node)) return 'outside'; const at = []; for (let n = node; n !== root; n = n.parentNode) at.unshift([...n.parentNode.childNodes].indexOf(n)); return at.join('.') + ':' + offset; };
	const s = getSelection(); const texts = []; const walk = n => { for (const c of n.childNodes) c.nodeType === 3 ? texts.push(c.data) : walk(c); }; walk(root);
	// Attributes by name; class names as they stand in the .module.css file.
	const draw = n => n.nodeType === 3 ? n.data : `<${n.localName}${[...n.attributes].filter(a => a.name !== 'data-focus-ring-managed').map(a => ` ${a.name}="${a.name === 'class' ? a.value.replace(/[\w-]+\.module__(\w+?)___\w+/g, '$1') : a.value}"`).sort().join('')}>${[...n.childNodes].map(draw).join('')}</>`;
	// A slot's state is JSON in the id; the order of its names tells nothing.
	const id = t => t.replace(/^slash-slot-state:(.*)$/s, (_, json) => 'slot ' + JSON.stringify(Object.entries(JSON.parse(decodeURIComponent(json))).sort()));
	return {html: [...document.querySelector('main').childNodes].map(draw).join(''), texts, toolbar: [...document.querySelectorAll('flx-lexical-selection-formatting-toolbar')].map(bar => draw(bar).replace(/ style="[^"]*"| data-flx="[^"]*"/g, '').replace(/<svg.*?<\/>(<\/>)?/g, '')), focus: document.activeElement?.dataset.formatIndex, selection: s.rangeCount ? place(s.anchorNode, s.anchorOffset) + ' ' + place(s.focusNode, s.focusOffset) : 'none', focused: document.activeElement === root,
		value: value?.segments ? {...value, segments: value.segments.map(s => ({...s, id: id(s.id)}))} : value, range: handle.current.getSelection(), before: handle.current.getTextUpToCursor(), log: log.splice(0)}; };

const words = ['hi', 'Hello', '**b', 'x** ', '*i*', '__u__', '~~s~~', '||sp||', '`c`', '```', '> ', '# ', '-# ', '@everyone', '@here ', ':smile:', ':heart: ', ' ', '  ', 'æøå', '😀', '👨‍👩‍👧', 'https://a.dk/x ', '[l](https://b.dk)', '\\*', '<@1>', '- a', '1. b', '@silent ', '\t', '||', '`', '*', '_', 'שלום', 'é'];
const emoji = {kind: 'standardEmoji', name: 'smile', surrogate: '😄', url: null, display: ':smile:'};
const payloads = [
	{kind: 'mention', mentionType: 'user', id: '7', display: '@Mira', wire: '<@7>'}, {kind: 'mention', mentionType: 'channel', id: '8', display: '#general', wire: '<#8>'},
	{kind: 'mention', mentionType: 'special', id: '@everyone', display: '@everyone', wire: '@everyone'}, {kind: 'customEmoji', emojiId: '99', animated: false, display: ':troll:', wire: '<:troll:99>'}, emoji, {kind: 'text', text: 'some text\nnext'}];
const options = [{type: 'user', name: 'user', description: 'Who', required: true}, {type: 'string', name: 'reason', description: 'Why', required: false}, {type: 'integer', name: 'days', description: '', required: false}, {type: 'boolean', name: 'quiet', description: 'Hush', required: true},
	{type: 'choice', name: 'kind', description: 'Kind', required: true, choices: [{name: 'One', value: '1'}, {name: 'Two', value: '2'}]}];
const kinds = {
	type: r => ['type', r.of(words)], letter: r => ['type', r.of([...'abc *_~`|>#:@.'])], key: r => ['press', r.of(['Backspace', 'Delete', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'])],
	shift: r => ['press', 'Shift+' + r.of(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'])], word: r => ['press', 'Control+' + r.of(['Backspace', 'Delete', 'ArrowLeft', 'ArrowRight', 'Shift+ArrowLeft', 'Shift+ArrowRight', 'Home', 'End'])],
	enter: r => ['press', r.of(['Shift+Enter', 'Shift+Enter', 'Shift+Enter', 'Enter'])], undo: r => ['press', r.of(['Control+z', 'Control+z', 'Control+y', 'Control+Shift+z'])], all: r => ['press', 'Control+a'],
	menu: r => r.n(2) ? ['type', r.of([' @', ' :', ' #', ' @mi', ' :b', '@'])] : ['press', r.of(['ArrowDown', 'ArrowUp', 'Enter', 'Tab', 'Escape', 'Shift+ArrowDown', 'Shift+Tab', 'Backspace'])],
	pick: r => ['pick', '#list li', r.n(3)], tool: r => r.n(3) ? ['pick', '[data-format-index]', r.n(6)] : ['press', r.of(['Alt+F10', 'Alt+F10', 'ArrowRight', 'ArrowUp', 'End', 'Escape', 'Enter', 'Tab'])], format: r => ['press', r.of(['Control+b', 'Control+i', 'Control+u', 'Tab', 'Shift+Tab', 'Escape'])], clip: r => ['press', r.of(['Control+c', 'Control+x', 'Control+v', 'Control+v'])],
	click: r => ['click', r.n(380), r.n(60), r.of([1, 1, 1, 2, 3])], drag: r => ['drag', r.n(380), r.n(60), r.n(380), r.n(60)], insert: r => ['insert', r.of(payloads), r.n(2) > 0], paste: r => ['paste', r.of(words) + r.of(['', '\n' + r.of(words), '\n\n> x\n```js\ncode\n```'])],
	slash: r => ['slash', r.of(['/ban', '/tag']), options.slice(r.n(4), 4 + r.n(2))], ime: r => ['ime', r.of(['か', 'n', 'ni']), r.of(['かな', 'ñ', '你好', '']), r.n(2) > 0], wrap: r => ['wrap', r.of(['**', '*', '`', '||', '~~'])], plain: r => ['plain'], hydrate: r => ['hydrate', r.of(words) + ' ' + r.of(words) + '\n' + r.of(words)], clear: r => ['clear'], blur: r => ['blur'], disable: r => ['disable'], pause: r => ['pause'],
};
const filters = ['from:', '-from:mira ', 'has:image', 'has:nope ', '-in:general ', 'before:2024-01-01 ', 'on:yesterday ', 'sort:relevance ', 'pinned:true ', 'pinned:', 'from: mira', 'hi ', 'a b', '"x y" ', ' ', 'æ😀 ', 'link:a.dk'];
const searchKinds = {
	filter: r => ['type', r.of(filters)], letter: r => ['type', r.of([...'abc :-"@'])], enter: r => ['press', r.of(['Enter', 'Shift+Enter', 'Escape', 'Tab'])], paste: r => ['paste', r.of(filters) + r.of(['', '\n' + r.of(filters)])], set: r => ['setValue', r.of(['', r.of(filters), r.of(filters) + ' ' + r.of(filters)])],
	range: r => ['setRange', r.n(12), r.n(14), r.of(['forward', 'backward', 'none'])], choose: r => ['call', r.of(['select', 'blur', 'focus', 'focus'])], open: r => ['setOpen', r.n(2) > 0], click: r => ['click', r.n(400), r.n(36), r.of([1, 1, 2, 3])], drag: r => ['drag', r.n(380), r.n(30), r.n(380), r.n(30)], ime: kinds.ime, blur: r => ['blur'], pause: r => ['pause'],
};
if (field === 'search') { for (const kind of ['key', 'shift', 'word', 'undo', 'all', 'clip']) searchKinds[kind] = kinds[kind]; Object.assign(kinds, searchKinds); }
const weights = field === 'search' ? {filter: 26, letter: 14, key: 26, shift: 8, word: 6, enter: 3, undo: 8, all: 1, clip: 6, click: 6, drag: 2, paste: 4, set: 3, range: 4, choose: 2, open: 1, ime: 5, blur: 1, pause: 1} : {menu: 8, pick: 1, tool: 3, type: 30, letter: 12, key: 26, shift: 8, word: 5, enter: 8, undo: 8, all: 1, format: 3, clip: 6, click: 6, drag: 2, insert: 7, paste: 4, slash: 2, ime: 4, wrap: 2, plain: .3, hydrate: .6, clear: .4, blur: .6, disable: .2, pause: 1};
const random = seed => { const n = m => (seed = seed * 48271 % 2147483647) % m; for (let i = 0; i < 4; i++) n(2); return {n, of: a => a[n(a.length)]}; };
const pick = r => { const bag = Object.entries(weights).filter(([k]) => !only || only.split(',').includes(k)); let at = r.n(1e6) / 1e6 * bag.reduce((s, [, w]) => s + w, 0); for (const [k, w] of bag) if ((at -= w) < 0) return kinds[k](r); return kinds[bag[0][0]](r); };

const act = async (p, [kind, ...a]) => { switch (kind) {
	case 'type': return p.keyboard.type(a[0].replace(/\t/g, ''));
	case 'press': return p.keyboard.press(a[0]);
	case 'click': return p.mouse.click(10 + a[0], 10 + a[1], {clickCount: a[2]});
	case 'drag': await p.mouse.move(10 + a[0], 10 + a[1]); await p.mouse.down(); await p.mouse.move(10 + a[2], 10 + a[3], {steps: 3}); return p.mouse.up();
	case 'insert': return p.evaluate(([payload, spacing]) => { const h = handle.current, s = h.getSelection() ?? {start: 0, end: 0}; h.replaceRange(s.start, s.end, payload, {leading: spacing, trailing: spacing}); }, a);
	case 'slash': return p.evaluate(([name, options]) => { const h = handle.current; h.insertSlashCommand(name, options, 0, h.getDisplayValue().length); }, a);
	case 'wrap': return p.evaluate(m => handle.current.wrapSelection(m, m), a[0]);
	case 'hydrate': return p.evaluate(t => handle.current.hydrate(t, []), a[0]);
	case 'clear': return p.evaluate(() => handle.current.clear());
	case 'plain': return p.evaluate(() => { chatInputSettings.renderComposerAsPlainText = !chatInputSettings.renderComposerAsPlainText; });
	case 'disable': await p.evaluate(() => render({disabled: true})); await p.keyboard.type('no'); await p.evaluate(() => { render({disabled: false}); handle.current.focus(); }); return;
	case 'blur': await p.evaluate(() => document.activeElement?.blur()); return p.evaluate(() => handle.current.focus());
	case 'setValue': return p.evaluate(value => setValue(value), a[0]);
	case 'setOpen': return p.evaluate(open => setOpen(open), a[0]);
	case 'setRange': return p.evaluate(range => handle.current.setRange(...range), a);
	case 'call': return p.evaluate(name => handle.current[name](), a[0]);
	case 'pick': { const at = await p.evaluate(([what, i]) => { const r = document.querySelectorAll(what)[i]?.getBoundingClientRect(); return r && [r.x + 5, r.y + 5]; }, a); if (at) await p.mouse.click(...at); return p.mouse.move(415, 395); }
	case 'pause': return p.evaluate(() => { const now = performance.now.bind(performance), d = Date.now.bind(Date); window.later = (window.later ?? 0) + 1500; if (!window.clock) { window.clock = true; Date.now = () => d() + window.later; } });
	case 'paste': return p.evaluate(text => { const data = new DataTransfer(); data.setData('text/plain', text); const e = new ClipboardEvent('paste', {clipboardData: data, bubbles: true, cancelable: true}); document.querySelector('[data-lexical-editor]').dispatchEvent(e); }, a[0]);
	// Windows tells the page of the key that begins an input method just before; without one the last key must be past.
	case 'ime': { const c = p.cdp; if (a[2]) await c.send('Input.dispatchKeyEvent', {type: 'rawKeyDown', key: 'Process', code: 'KeyN', windowsVirtualKeyCode: 229}); else await new Promise(done => setTimeout(done, 40)); await c.send('Input.imeSetComposition', {text: a[0], selectionStart: a[0].length, selectionEnd: a[0].length}); if (a[1]) await c.send('Input.imeSetComposition', {text: a[1], selectionStart: a[1].length, selectionEnd: a[1].length}); return c.send('Input.insertText', {text: a[1]}); }
	default: throw Error(kind);
} };

// The clipboard belongs to the whole browser, so every page has one of its own.
const browsers = []; const failures = [], broken = []; let ran = 0;
const open = async (server, browser, seed) => { const context = await browser.newContext({viewport: {width: 420, height: 400}, permissions: ['clipboard-read', 'clipboard-write'], locale: 'en-GB'}), p = await context.newPage(); p.setDefaultTimeout(5000); p.errors = []; p.on('pageerror', e => p.errors.push(e.stack)); p.on('console', m => m.type() === 'error' && p.errors.push(m.text())); if (process.env.LOG) p.on('console', m => m.type() === 'log' && console.log('AB'[servers.indexOf(server)], m.text())); p.cdp = await context.newCDPSession(p);
	if (coverage) await p.coverage.startJSCoverage({resetOnNavigation: false}); await p.goto(`http://127.0.0.1:${server.address().port}/`); await p.waitForFunction(() => window.ready); await p.evaluate(() => ready);
	await p.evaluate(([on, field]) => { if (field === 'search') mountSearch(); else mount({initialValue: '', emojis: true, suggests: on}); handle.current.focus(); }, [seed % 2 === 0, field]); return p; };
// After the mouse the browser may move the focus and the selection a little later.
const settle = (p, kind) => p.evaluate(ms => new Promise(r => setTimeout(r, ms)), kind === 'click' || kind === 'drag' || kind === 'pick' || kind === 'blur' ? 40 : 8);
const diff = (a, b) => { const out = []; for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) { const [x, y] = [JSON.stringify(a[k]), JSON.stringify(b[k])]; if (x === y) continue; let at = 0; while (x?.[at] === y?.[at] && at < x?.length) at++; const cut = t => (at > 60 ? '…' : '') + t?.slice(Math.max(0, at - 60), at + 160); out.push(`   ${k}\n     A ${cut(x)}\n     B ${cut(y)}`); } return out; };
const covered = [];
const run = async (seed, own) => { const r = random(seed * 7919), pages = await Promise.all(servers.map((s, i) => open(s, own[i], seed))), done = [];
	try { for (let i = 0; i < steps; i++) { const step = pick(r); done.push(JSON.stringify(step)); if (process.env.TRACE) console.log(seed, i, done.at(-1));
		const seen = await Promise.all(pages.map(async p => { await act(p, step).catch(e => p.errors.push('step: ' + e.message.split('\n')[0])); await settle(p, step[0]); return {...await p.evaluate(state), errors: p.errors.splice(0).map(e => folders.length > 1 && e.startsWith('step') ? e : e.slice(0, 1500))}; }));
		const what = pages.length > 1 ? diff(...seen) : seen[0].errors; if (show && Number(show) === seed) console.log(done.at(-1) + '\n   ' + JSON.stringify(seen[0])); ran++;
		// The present field gives up when half a slash command was deleted; the Rust one goes on.
		if (pages.length > 1 && seen[0].errors.some(e => e.includes('Invariant failed')) && !seen[1].errors.length) { broken.push(seed); break; }
		if (what.length) { failures.push(seed); console.log(`seed ${seed} step ${i} after\n   ${done.slice(-8).join('\n   ')}\n${what.join('\n').slice(0, 3000)}`); break; } } }
	catch (e) { failures.push(seed); console.log(`seed ${seed}: ${e.message}`); }
	if (coverage) covered.push(...await pages[0].coverage.stopJSCoverage()); await Promise.all(pages.map(p => p.context().close())); };
const queue = Array.from({length: to - from + 1}, (_, i) => from + i); const started = Date.now();
await Promise.all(Array.from({length: Math.min(jobs, queue.length)}, async () => { const own = await Promise.all(servers.map(() => chromium.launch())); browsers.push(...own); while (queue.length) await run(queue.shift(), own); }));
if (coverage) { const file = covered.filter(c => c.url.endsWith('/entry.js')), hits = new Map(); for (const c of file) for (const f of c.functions) { const g = f.ranges[0], key = g.startOffset + '-' + g.endOffset; hits.set(key, [f.functionName, (hits.get(key)?.[1] ?? 0) + g.count]); } fs.writeFileSync(coverage, JSON.stringify([...hits])); }
console.log(`${ran} steps, ${failures.length} of ${to - from + 1} runs failed${broken.length ? `, ${broken.length} ended where the present field breaks (${broken.sort((a, b) => a - b).join(' ')})` : ''}${failures.length ? ': ' + failures.join(' ') : ''} (${((Date.now() - started) / 1000).toFixed(0)} s)`);
await Promise.all(browsers.map(b => b.close())); servers.forEach(s => s.close()); process.exit(failures.length ? 1 : 0);
