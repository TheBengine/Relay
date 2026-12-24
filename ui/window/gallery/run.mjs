// SPDX-License-Identifier: AGPL-3.0-or-later
// Drives both sides of the gallery; see run.sh.
import fs from 'node:fs';
import http from 'node:http';
import {spawnSync} from 'node:child_process';
import path from 'node:path';
import {createRequire} from 'node:module';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {inside} from '../scripts/inside.mjs';

const {chromium} = createRequire(process.env.NODE_PATH + '/')('playwright');
const here = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2), dir = args.shift(), value = (n) => { const i = args.indexOf(n); return i < 0 ? undefined : args.splice(i, 2)[1]; };
const pictures = value('--pictures'), show = args.includes('--show'), only = args.filter((a) => !a.startsWith('--')).join(',').split(',');
const steps = {};
for (const f of fs.readdirSync(here + '/steps')) Object.assign(steps, (await import(pathToFileURL(here + '/steps/' + f))).default);

const types = {js: 'text/javascript', css: 'text/css', wasm: 'application/wasm', svg: 'image/svg+xml', png: 'image/png', webp: 'image/webp'};
const picture = '<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="720" preserveAspectRatio="none" viewBox="0 0 16 9"><path fill="#27496d" d="M0 0h16v9H0z"/><path fill="#e8a33d" d="M0 9 7 3l4 3 2-2 3 5z"/><circle cx="12" cy="2" r="1.2" fill="#f6e7b4"/></svg>';
const recorded = {'101': ['ogg', 'audio/ogg', '-f lavfi -i sine=frequency=440:duration=12 -c:a libopus'], '102': ['webm', 'video/webm', '-f lavfi -i testsrc=size=640x360:rate=10:duration=8 -f lavfi -i sine=duration=8 -c:v libvpx -b:v 300k -c:a libopus']};
const texts = {'201': 'one\ntwo\n\nfour is a longer line than the others\n'.repeat(30), '202': 'name,age,city\nAnna,31,"Aarhus, C"\nBo,4,Vejle\n', '203': 'fn main() {\n    println!("hello");\n}\n', '204': 'n,' + Array.from({length: 55}, (_, i) => 'c' + i).join(',') + '\n' + Array.from({length: 130}, (_, i) => `${i},a "b" ${i}\n`).join('')};
const media = (u, q, r) => {
	const id = u.split('/').pop();
	if (texts[id]) return r.setHeader('content-type', 'text/plain'), r.end(texts[id]);
	if (!recorded[id]) return r.setHeader('content-type', types.svg), r.end(picture);
	const [ending, type, how] = recorded[id], file = inside(dir, `${id}.${ending}`);
	if (!fs.existsSync(file)) spawnSync('ffmpeg', ['-loglevel', 'error', '-y', ...how.split(' '), file]);
	const all = fs.readFileSync(file), [, from, to] = /bytes=(\d+)-(\d*)/.exec(q.headers.range ?? '') ?? [];
	r.setHeader('content-type', type); r.setHeader('accept-ranges', 'bytes');
	if (from === undefined) return r.end(all);
	const end = to ? +to : all.length - 1;
	r.writeHead(206, {'content-range': `bytes ${from}-${end}/${all.length}`}); r.end(all.subarray(+from, end + 1));
};
// What a server says, from texts/answers.json; changes are noted, both sides must ask for the same.
const answers = JSON.parse(fs.readFileSync(here + '/texts/answers.json', 'utf8'));
const answered = (q, r, path) => {
	const answer = answers[`${q.method} ${path}`];
	r.setHeader('content-type', 'application/json');
	if (answer === undefined) return r.writeHead(404), r.end('{"code":"UNKNOWN_GUILD","message":"Not here"}');
	r.end(JSON.stringify(answer).replaceAll('"@/', `"http://${q.headers.host}/`));
};
const html = (side) => `<!doctype html><html lang="en-GB" class="platform-web platform-linux theme-dark window-focused" dir="ltr" style="--saturation-factor: 1; --user-select: none; --markup-strikethrough-color: color-mix(in srgb, currentColor 55%, transparent);"><head><style>:root { --font-size: 1rem; --chat-horizontal-padding: 1rem; --message-group-spacing: 1rem; }</style><link rel="stylesheet" href="/assets/window.css"><link rel="icon" href="data:,"></head><body><main style="padding: 24px"></main></body><script type="module">${side === 'original' ? `import '/original.js';` : `import * as g from '/rust/gallery.js'; await g.default(); window.gallery = g;`} window.ready = 1;</script></html>`;
const server = http.createServer((q, r) => {
	const u = decodeURIComponent(q.url.split('?')[0]);
	if (u === '/o' || u === '/r') return r.setHeader('content-type', 'text/html'), r.end(html(u === '/o' ? 'original' : 'rust'));
	// Asked of the server when a message is about to be deleted.
	if (u.endsWith('/.well-known/fluxer')) return r.setHeader('content-type', 'application/json'), r.end('{}');
	// A community's own emoji; ids from 3 on are missing.
	if (/^\/media\/emojis\/[12]/.test(u)) return r.setHeader('content-type', types.svg), fs.createReadStream(dir + '/page/static/emoji/1f389.svg').pipe(r);
	// Pictures of people and communities; "lost" is none, a moving one ("a_...") looks another way.
	if (/^\/media\/(avatars|icons|guilds)\//.test(u)) return r.setHeader('content-type', types.svg), r.end(u.includes('lost') ? 'nothing' : `<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path fill="${u.includes('/a_') ? 'crimson' : 'teal'}" d="M0 0h64v64H0z"/><circle cx="24" cy="24" r="20" fill="gold"/></svg>`);
	// Pictures, recordings and videos of messages; 404 is one that is gone.
	if (/^\/media\/(attachments|previews|gifs|stickers)\/(?!404)/.test(u)) return media(u, q, r);
	const asked = /^\/api\/v1(\/.*)/.exec(u);
	if (asked) return answered(q, r, asked[1]);
	const f = /^\/(original\.js|rust\/)/.test(u) ? inside(dir, u) : inside(dir + '/page', u);
	r.setHeader('content-type', types[f.split('.').pop()] ?? 'application/octet-stream');
	fs.createReadStream(f).on('error', () => r.writeHead(404).end()).pipe(r);
}).listen(0, '127.0.0.1');
await new Promise((r) => server.on('listening', r));
const base = `http://127.0.0.1:${server.address().port}`, browser = await chromium.launch();

/** One line per element, attributes sorted, ids numbered in the order they appear. */
const read = () => {
	const known = new Map(), nameless = /(?:base-ui-|radix-|floating-ui-)?(?:«r[0-9a-z]+»|_r_[0-9a-z]+_|:r[0-9a-z]+:)|react-aria-?[:\w-]*\d[:\w-]*|(?<=^blob:.*)[0-9a-f]{8}-[0-9a-f-]{27}/g;
	const mask = (v) => v.replace(nameless, (id) => { if (!known.has(id)) known.set(id, `#${known.size + 1}`); return known.get(id); });
	const near = (v) => v.replace(/-?\d+\.\d+/g, (n) => String(Math.round(n * 50) / 50));
	const lines = [], at = document.activeElement, walk = (node, depth) => {
		if (node.nodeType === 3) { if (node.data) lines.push(' '.repeat(depth) + JSON.stringify(node.data)); return; }
		if (node.nodeType !== 1 || /^(SCRIPT|STYLE)$/i.test(node.nodeName)) return;
		// Lexical's own empty place for suggestions, which the window draws elsewhere.
		if (node.matches('body > div[aria-hidden]:not([class]):not(:has(> [class], > * > *))')) return;
		const attrs = [...node.attributes].map(({name, value}) => {
			if (name === 'class') { value = value.split(/\s+/).filter(Boolean).sort().join(' '); }
			if (name === 'style') { value = [...node.style].map((p) => `${p}: ${node.style.getPropertyValue(p)}`).sort().join('; '); if (!value) return ''; value = near(value); }
			// Popouts count on from one scene to the next.
			if (/^(id|aria-controls|data-popout-key)$/.test(name) && /^\d+$/.test(value)) value = `_r_popout${value}_`;
			return ` ${name}="${mask(value)}"`;
		}).sort().join('');
		const own = 'value' in node && /^(INPUT|TEXTAREA|SELECT)$/.test(node.nodeName) ? ` .value=${JSON.stringify(node.value)}${/^(checkbox|radio)$/.test(node.type) ? ' .checked=' + node.checked : ''}` : '';
		lines.push(`${' '.repeat(depth)}<${node.nodeName.toLowerCase()}${attrs}>${own}${node === at ? '   <== focus' : ''}`);
		for (const child of node.childNodes) walk(child, depth + 1);
	};
	walk(document.body, 0);
	return lines;
};
/** Until nothing moves: no animation that ends, and the page the same for three frames. */
const settle = () => new Promise((resolve) => {
	const from = performance.now(); let last = '', same = 0;
	const look = () => {
		const moving = document.getAnimations().some((a) => a.playState === 'running' && a.effect?.getComputedTiming().iterations !== Infinity);
		const now = document.body.outerHTML;
		same = !moving && now === last ? same + 1 : 0; last = now;
		if (same >= 4 || performance.now() - from > 2500) resolve(); else requestAnimationFrame(look);
	};
	look();
});
const sides = [];
for (const u of ['/o', '/r']) {
	const context = await browser.newContext({viewport: {width: 900, height: 640}, locale: 'en-GB', timezoneId: 'Europe/Copenhagen', reducedMotion: args.includes('--reduced') ? 'reduce' : 'no-preference', permissions: ['clipboard-read', 'clipboard-write']});
	const page = await context.newPage(); page.setDefaultTimeout(3000); page.errors = [];
	page.on('pageerror', (e) => page.errors.push(e.stack ?? String(e))); page.on('console', (m) => m.type() === 'error' && page.errors.push(m.text().startsWith('Failed to load resource') ? `Failed to load resource ${m.location().url.replace(/^\w+:\/\/[^/]+/, '')}` : m.text()));
	page.on('request', (q) => { const to = new URL(q.url()); if (to.pathname.startsWith('/api/v1/')) page.asked.push(`${q.method()} ${to.pathname.slice(7)}${to.search} ${sorted(q.postData())}`); }); page.asked = [];
	page.open = async () => { await page.goto(base + u, { timeout: 20000 }); await page.waitForFunction(() => window.ready, null, {timeout: 30000}).catch(() => { console.log(`${u === '/o' ? 'original' : 'Rust'} does not start\n   ${page.errors.join('\n').slice(0, 6000)}`); process.exit(1); }); await page.waitForTimeout(100); page.errors.length = 0; };
	sides.push(page);
}
await Promise.all(sides.map((p) => p.open()));
const names = await Promise.all(sides.map((p) => p.evaluate(() => [...gallery.names()])));
for (const n of names[0]) if (!names[1].includes(n)) console.log(`only original  ${n}`);
for (const n of names[1]) if (!names[0].includes(n)) console.log(`only Rust      ${n}`);

const sorted = (body) => { try { return JSON.stringify(JSON.parse(body), (_, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort()) : v); } catch { return body ?? ''; } };
/** 'click <css>', 'hover <css>', 'press Tab', 'type abc', 'wait 300', 'mouse 10 20', 'down', 'up' or a function of the page. */
const act = (p, step) => {
	if (typeof step === 'function') return step(p);
	const [, verb, rest] = step.match(/^(\S+) ?([\s\S]*)$/);
	switch (verb) {
		case 'click': return p.click(rest);
		case 'right': return p.click(rest, {button: 'right'});
		case 'hover': return p.hover(rest);
		case 'focus': return p.focus(rest);
		case 'press': return p.keyboard.press(rest);
		case 'type': return p.keyboard.type(rest);
		case 'wait': return p.waitForTimeout(+rest);
		case 'mouse': return p.mouse.move(...rest.split(' ').map(Number), {steps: 4});
		case 'down': return p.mouse.down();
		case 'up': return p.mouse.up();
		default: throw new Error('no such step: ' + step);
	}
};
const same = async (buffers, most = 24) => sides[0].evaluate(async ([list, most]) => {
	const [a, b] = await Promise.all(list.map(async (s) => {
		const image = await createImageBitmap(await (await fetch('data:image/png;base64,' + s)).blob());
		const context = new OffscreenCanvas(image.width, image.height).getContext('2d'); context.drawImage(image, 0, 0);
		return context.getImageData(0, 0, image.width, image.height).data;
	}));
	let off = 0; for (let i = 0; i < a.length; i += 4) if (Math.abs(a[i] - b[i]) > most || Math.abs(a[i + 1] - b[i + 1]) > most || Math.abs(a[i + 2] - b[i + 2]) > most) off++;
	return off;
}, [buffers.map((b) => b.toString('base64')), most]);

let failed = 0, ran = 0;
for (const name of names[0].filter((n) => names[1].includes(n) && only.some((o) => n.startsWith(o)))) {
	ran++; let problem = '', at = 'start';
	const check = async () => {
		await Promise.all(sides.map((p) => p.evaluate(settle)));
		const [a, b] = await Promise.all(sides.map((p) => p.evaluate(read)));
		const [x, y] = await Promise.all(sides.map((p) => p.evaluate(() => gallery.take_log())));
		if (x !== y) problem += `\n   callbacks: ${JSON.stringify(x)}\n   Rust:      ${JSON.stringify(y)}`;
		const asked = sides.map((p) => p.asked.splice(0).sort().join('\n'));
		if (asked[0] !== asked[1]) problem += `\n   asked: ${asked[0]}\n   Rust:  ${asked[1]}`;
		if (a.join('\n') !== b.join('\n')) {
			fs.writeFileSync(dir + '/a.txt', a.join('\n')); fs.writeFileSync(dir + '/b.txt', b.join('\n'));
			const lines = spawnSync('diff', ['-U0', dir + '/a.txt', dir + '/b.txt'], {encoding: 'utf8'}).stdout.split('\n').slice(2).filter((l) => /^[-+]/.test(l));
			problem += `\n   ${lines.length} lines differ (- original, + Rust)\n   ` + lines.slice(0, show ? 60 : 8).map((l) => l.slice(0, show ? 700 : 330)).join('\n   ');
		}
		const shots = await Promise.all(sides.map((p) => p.screenshot({animations: 'disabled', caret: 'hide'})));
		if (pictures) { fs.mkdirSync(pictures, {recursive: true}); shots.forEach((s, i) => fs.writeFileSync(`${pictures}/${name.replaceAll('/', '-')}-${at.replace(/\W+/g, '_').slice(0, 40)}-${i ? 'rust' : 'original'}.png`, s)); }
		if (!shots[0].equals(shots[1])) {
			let off = await same(shots);
			// The original against itself: up to a dozen pixels at the edges of masked pictures differ by up to 58.
			if (off && off < 20) off = await same(shots, 64);
			if (off) problem += `\n   ${off} pixels differ`;
		}
		// Something neither side found is part of the scene.
		const lost = (p) => [...new Set(p.errors.filter((e) => e.startsWith('Failed to load resource')))].sort().join();
		if (lost(sides[0]) === lost(sides[1])) sides[1].errors = sides[1].errors.filter((e) => !e.startsWith('Failed to load resource'));
		// A refusal of the server that both write down is no fault.
		const logged = (e) => /^(%c\[.*\[Error\]|HttpError: )/.test(e);
		if (sides.every((p) => p.errors.some(logged))) sides[1].errors = sides[1].errors.filter((e) => !logged(e));
		if (problem && show && sides[0].errors.length) problem += '\n   original says: ' + sides[0].errors.join('\n').slice(0, 1500);
		if (sides[1].errors.length) problem += '\n   ' + sides[1].errors.join('\n').slice(0, 900);
		if (problem) throw new Error(`after "${at}"${problem}`);
	};
	try {
		await Promise.all(sides.map(async (p) => { await p.mouse.move(899, 639); p.errors.length = 0; await p.evaluate((n) => { gallery.take_log(); gallery.show(n, document.querySelector('main')); }, name); }));
		await check();
		for (const [i, step] of (steps[name] ?? []).entries()) {
			at = `${i + 1}: ${typeof step === 'function' ? String(step).slice(0, 80) : step}`;
			const results = await Promise.allSettled(sides.map((p) => act(p, step)));
			results.forEach((r, i) => { if (r.status === 'rejected') problem += `\n   ${i ? 'Rust' : 'original'}: ${String(r.reason.message).split('\n')[0]}`; });
			await check();
		}
		console.log(`ok   ${name}`);
	} catch (e) { failed++; console.log(`FAIL ${name} ${e.message.startsWith('after') ? '' : `at "${at}" `}${e.message}`); }
	const clean = await Promise.all(sides.map((p) => p.evaluate(() => { gallery.clear(); return new Promise((r) => setTimeout(() => r(document.querySelector('main').childNodes.length === 0 && document.body.children.length <= 2), 50)); }).catch(() => false)));
	// What stays behind (or a panic) must not touch the next scene.
	await Promise.all(sides.map((p, i) => clean[i] && !(i && p.errors.length) ? p.mouse.up() : p.open()));
}
console.log(`${ran - failed} of ${ran} scenes the same`);
await browser.close(); server.close(); process.exit(failed ? 1 : 0);
