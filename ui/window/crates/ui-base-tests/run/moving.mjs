// The original framer-motion and ours side by side in one page, with the same steps at the same time.
import {test, is, page, oracle} from './harness.mjs';

/** Shows a scene in both, does the steps ([ms, step]) and samples every frame of `ms`. */
const both = async (name, ms, steps = []) => page.evaluate(async ({name, ms, steps}) => {
	const main = document.querySelector('main'); main.innerHTML = '<section></section><section></section>';
	main.style.cssText = 'position:relative;display:block'; const [a, b] = main.children;
	for (const side of [a, b]) side.style.cssText = 'position:absolute;top:0;left:0;width:1000px';
	t.take_log(); o.take_log();
	const box = e => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };
	const read = side => Object.fromEntries([...side.querySelectorAll('[data-k]')].map(e => { const s = getComputedStyle(e), m = s.transform === 'none' ? [1, 0, 0, 1, 0, 0] : s.transform.match(/-?[\d.e-]+/g).map(Number).slice(-6);
		const back = s.backgroundColor.match(/[\d.]+/g).map(Number); return [e.dataset.k, [+s.opacity, ...m, parseFloat(s.height), parseFloat(s.width), parseFloat(s.borderTopLeftRadius), ...back, back.length < 4 ? 1 : 0, +e.inert].slice(0, 15).concat(box(e))]; }));
	o.show(name, a); t.show(name, b);
	const out = [], start = performance.now(), todo = [...steps];
	await new Promise(done => { const frame = () => { const now = performance.now() - start; out.push([now, read(a), read(b)]);
		while (todo.length && todo[0][0] <= now) window.dispatchEvent(new CustomEvent('go', {detail: todo.shift()[1]}));
		now < ms ? requestAnimationFrame(frame) : done(); }; requestAnimationFrame(frame); });
	const html = side => side.innerHTML.replace(/ (style|tabindex)="[^"]*"/g, ''); const ends = [a, b].map(html);
	const styles = [a, b].map(side => [...side.querySelectorAll('[data-k]')].map(e => [e.dataset.k, e.getAttribute('style')?.replace(/\s/g, '').split(';').sort().join(';'), e.getAttribute('tabindex')]));
	const logs = [o.take_log(), t.take_log()]; o.clear(); t.clear(); return {out, ends, styles, logs};
}, {name, ms, steps});

/** Every one of our values lies within what the original showed 34 ms before or after. */
const alike = ({out, ends, styles, logs}, {slack = 40, html = true} = {}) => {
	let moved = 0; const bad = [];
	for (const [time, , ours] of out) {
		if (time < 20) continue; // Ours is shown a little after theirs.
		const near = out.filter(([other]) => Math.abs(other - time) <= slack).map(([, theirs]) => theirs);
		for (const key of Object.keys(ours)) { const seen = near.map(n => n[key]).filter(Boolean);
			if (!seen.length) { bad.push(`${time.toFixed()} ms: ${key} is only on our side`); continue; }
			if (seen.length < near.length) continue; // One of them has just come or gone.
			ours[key].forEach((v, n) => { const all = seen.map(s => s[n]), low = Math.min(...all), high = Math.max(...all), by = 0.01 + (high - low) * 0.25 + (n > 4 ? 0.3 : 0);
				if (v < low - by || v > high + by) bad.push(`${time.toFixed()} ms: ${key}[${n}] is ${v}, theirs ${low}..${high}`); if (high - low > 0.02) moved++; }); }
		const all = near.map(n => Object.keys(n)); for (const key of all[0] ?? []) if (!(key in ours) && all.every(k => k.includes(key))) bad.push(`${time.toFixed()} ms: ${key} is only on their side`);
	}
	if (process.env.TIMES) for (const [time, a, b] of out) console.log(time.toFixed(), JSON.stringify([a, b].map(s => Object.fromEntries(Object.entries(s).map(([k, v]) => [k, v.slice(0, 8).map(n => +n.toFixed(2)).join()])))));
	if (bad.length) throw Error(`${bad.length} differ\n${bad.slice(0, 12).join('\n')}\n${logs.join('\n')}`);
	if (!moved) throw Error('nothing moved');
	if (html) { is(ends[1], ends[0], 'at the end'); is(styles[1], styles[0], 'styles at the end'); }
	is(logs[1], logs[0], 'told');
};
const scene = (name, ms, steps, options) => test(name, async () => { await oracle('moving'); alike(await both(name, ms, steps), options); }, {page: false});

await test('solvers', async () => {
	const bad = await page.evaluate(async () => {
		const {spring, keyframes} = await import('motion-dom'), out = [], N = NaN, times = [0, 1, 8, 16.7, 40, 77, 120, 200, 333, 500, 800, 1500, 4000];
		const check = (what, ours, theirs) => ours.forEach((v, i) => { const w = theirs[i], same = typeof w === 'number' ? Math.abs(v - w) < 1e-6 * Math.max(1, Math.abs(w)) : v === w; if (!same) out.push(`${what} at ${times[i]}: ${v}, want ${w}`); });
		const opts = ([stiffness, damping, mass, duration, bounce, velocity]) => Object.fromEntries(Object.entries({stiffness, damping, mass, duration: duration * 1000, bounce, velocity}).filter(([, v]) => !Number.isNaN(v)));
		for (const s of [[400, 25, 0.8, N, N, N], [100, 10, N, N, N, 900], [100, 20, 1, N, N, N], [300, 80, 1, N, N, -500], [N, N, N, 0.8, 0.35, N], [N, N, N, 0.5, 0, N], [N, N, N, 0.4, -0.3, N], [550, 30, N, N, N, N], [N, N, N, N, 0.35, N]])
			for (const [a, b] of [[0, 200], [1, 0], [0.5, 1.5]]) { const g = spring({...opts(s), keyframes: [a, b]}); check(`spring ${s} ${a}-${b}`, t.moved(true, s, [], `${a}`, `${b}`, times).slice(0, -1), times.map(x => g.next(x).value)); }
		const names = ['easeIn', 'easeOut', 'easeInOut', 'circIn', 'circOut', 'backIn', 'backOut', 'backInOut', 'anticipate'], none = [N, N, N, 0.5, N, N];
		const pairs = [['0', '10'], ['0%', '-50%'], ['#ff0000', 'rgba(0, 0, 255, 0.5)'], ['blur(0px) brightness(1)', 'blur(12px) brightness(0.5)'], ['0px 0px 4px #000', '1px 2px 8px #fff'], ['hsl(120, 50%, 40%)', '#abc'], ['translate3d(0px, 1px, 2px)', 'translate3d(3px, 4px, 5px)'], ['none', 'hidden']];
		names.forEach((ease, n) => { for (const [a, b] of pairs) { const v = x => Number.isNaN(+x) ? x : +x, g = keyframes({duration: 500, keyframes: [v(a), v(b)], ease}); check(`${ease} ${a}-${b}`, t.moved(false, none, [n], a, b, times).slice(0, -1), times.map(x => g.next(x).value)); } });
		for (const ease of [[0.22, 1, 0.36, 1], [0.4, 0, 0.2, 1], [0.25, 0.1, 0.25, 1]]) { const g = keyframes({duration: 500, keyframes: [0, 1], ease}); check(`${ease}`, t.moved(false, none, ease, '0', '1', times).slice(0, -1), times.map(x => g.next(x).value)); }
		return out;
	});
	if (bad.length) throw Error(`${bad.length}\n${bad.slice(0, 15).join('\n')}`);
}, {page: false});
await scene('tween', 450);
await scene('spring', 1500, [[50, 1], [200, 0]]);
await scene('chosen', 1500, [[50, 1], [180, 0]]);
await scene('of', 900, [[50, 1], [250, 0]]);
await scene('frames', 1200, [], {html: false});
await scene('height', 1000, [[50, 1], [200, 0], [600, 1]]);
await scene('presence', 1200, [[50, 1], [150, 0], [500, 1], [900, 0]]);
await scene('wait', 1300, [[50, 1], [500, 2], [560, 3], [900, 4]]);
await scene('carousel', 1300, [[50, 1], [600, 2]]);
await scene('place', 700, [[300, 1]]);
await scene('values', 1700, [[50, 1], [200, 2]]);
await scene('list', 900, [[250, 1], [400, 2]]);
await scene('list', 1100, [[250, 1], [700, 2]]);
// Where they are seen, not only how they are written: the box is measured too.
await scene('tabs', 1500, [[50, 1], [130, 2], [180, 0], [900, 3]]);
await scene('tabs around', 1200, [[100, 1], [250, 2]]);
await scene('tiles', 700, [[50, 1], [130, 0], [150, 1]]);
await scene('row', 2400, [[50, 1], [130, 2], [900, 0]]);
await scene('grows', 1400, [[50, 1], [400, 0]]);
await scene('badge', 1500, [[50, 1], [150, 0], [700, 1], [720, 2]]);
await scene('folder', 1300, [[50, 1], [150, 0], [500, 1], [900, 0]]);
await scene('bar', 1000, [[300, 1], [480, 0], [500, 1]]);
await scene('pill', 800, [[400, 1]]);
await scene('surface', 1300, [[50, 1], [150, 2], [600, 3]]);

// The pointer is over both: ours is on top, so it plays the same events on theirs.
for (const name of ['gestures', 'pill']) await test(name, async () => {
	await oracle('moving');
	await page.mouse.move(10, 500);
	const run = both(name, 1600);
	const at = [[100, 330, 120], [500, 'down'], [700, 10, 10], [900, 'up'], [1100, 330, 120], [1200, 'down'], [1300, 'up']], start = Date.now();
	await page.evaluate(() => { const same = e => { if (!e.isTrusted) return; const [a, b] = document.querySelectorAll('[data-k]'); if (e.target === b) a.dispatchEvent(new PointerEvent(e.type, e)); };
		for (const kind of ['pointerenter', 'pointerleave', 'pointerdown', 'pointerup', 'mouseover', 'mouseout']) document.addEventListener(kind, same, true); });
	for (const [time, x, y] of at) { await new Promise(r => setTimeout(r, time - (Date.now() - start))); typeof x === 'string' ? await page.mouse[x]() : await page.mouse.move(x, y); }
	const seen = await run; alike(seen);
	const scales = seen.out.map(([, , ours]) => ours.a[1]); if (Math.max(...scales) < 1.29 || !seen.out.some(([, , {a}]) => name === 'pill' ? a[6] > 7.9 && a[1] > 1.2 : Math.abs(a[1] - 0.9) < 0.01)) throw Error('not hovered and pressed');
}, {page: false});
await test('tween', async () => {
	await page.waitForTimeout(500);
	const asked = await page.evaluate(async () => { let n = 0; const real = window.requestAnimationFrame; window.requestAnimationFrame = f => { n++; return real.call(window, f); };
		await new Promise(r => setTimeout(r, 300)); window.requestAnimationFrame = real; return n; });
	is(asked, 0, 'frames while nothing moves');
});
// While the window is made wider or narrower nothing glides.
await test('tabs', async () => {
	const size = page.viewportSize();
	await page.setViewportSize({width: size.width - 100, height: size.height}); await page.waitForTimeout(40);
	const seen = await page.evaluate(async () => { window.dispatchEvent(new CustomEvent('go', {detail: 1})); await new Promise(r => setTimeout(r, 40)); return document.querySelector('main [data-k]').style.transform; });
	await page.setViewportSize(size);
	if (seen && seen !== 'none') throw Error(`glides: ${seen}`);
});
