// Which of these stay green tells whether the Rust side does what the library did.
import {test, is, page, oracle, open} from './harness.mjs';

// Random pages: nested boxes that scroll, clip, scale, turn and stand anywhere; then both place the same thing.
await test('compute-position', async () => {
	const report = await page.evaluate(async () => {
		const lib = await import('@floating-ui/dom');
		let seed = 7; const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
		const pick = (...list) => list[Math.floor(rnd() * list.length)], int = (a, b) => Math.floor(a + rnd() * (b - a + 1)), maybe = (p, v, w = null) => (rnd() < p ? v() : w);
		const all = ['top', 'right', 'bottom', 'left'].flatMap(s => [s, s + '-start', s + '-end']);
		const main = document.querySelector('main'), wrong = []; let compared = 0; const seen = {};
		const box = parent => { const el = document.createElement(rnd() < 0.06 ? 'section' : 'div'); const s = el.style;
			s.position = pick('static', 'static', 'relative', 'absolute', 'fixed'); if (s.position !== 'static') { s.left = int(-30, 300) + 'px'; s.top = int(-30, 250) + 'px'; }
			s.width = int(80, 600) + 'px'; s.height = int(60, 450) + 'px'; s.overflow = pick('visible', 'visible', 'auto', 'hidden', 'scroll', 'clip'); s.border = int(0, 6) + 'px solid'; s.padding = int(0, 20) + 'px'; s.margin = int(0, 9) + 'px';
			if (rnd() < 0.2) s.transform = pick('scale(0.8)', 'scale(1.35, 0.7)', 'translate(13.4px, 7.7px)', 'rotate(4deg)', 'scale(0.5) translateX(20px)');
			if (rnd() < 0.05) s.willChange = 'transform'; if (rnd() < 0.05) s.contain = 'paint'; if (rnd() < 0.05) s.filter = 'blur(0px)'; if (rnd() < 0.08) s.direction = pick('rtl', 'ltr'); if (rnd() < 0.05) s.display = pick('inline', 'inline-block', 'flex', 'contents');
			const fill = document.createElement('div'); fill.style.cssText = `width:${int(10, 900)}px;height:${int(10, 700)}px`; if (rnd() < 0.7) el.append(fill); parent.append(el); return el; };
		const small = (parent, kind) => { let el;
			if (rnd() < 0.05) { el = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); el.style.cssText = `width:${int(5, 90)}px;height:${int(5, 60)}px`; }
			else { el = document.createElement('div'); el.style.cssText = `width:${int(4, kind ? 260 : 120) + pick(0, 0, 0.4)}px;height:${int(4, kind ? 220 : 60)}px;box-sizing:${pick('border-box', 'content-box')};padding:${int(0, 6)}px`; }
			parent.append(el); return el; };
		for (let page = 0; page < 1500; page++) {
			main.replaceChildren(); document.documentElement.removeAttribute('style'); document.body.removeAttribute('style');
			if (rnd() < 0.15) document.documentElement.dir = 'rtl'; else document.documentElement.removeAttribute('dir');
			if (rnd() < 0.3) document.body.style.position = 'relative'; if (rnd() < 0.2) document.body.style.margin = '0'; if (rnd() < 0.1) document.body.style.overflow = pick('hidden', 'auto', 'scroll'); if (rnd() < 0.05) document.documentElement.style.scrollbarGutter = pick('stable', 'stable both-edges'); if (rnd() < 0.08) document.documentElement.style.overflow = 'scroll';
			const boxes = [main]; for (let n = int(0, 5); n > 0; n--) boxes.push(box(pick(...boxes)));
			const reference = small(pick(...boxes)), floating = small(pick(...boxes), true); if (!(floating instanceof HTMLElement)) continue;
			const top = rnd() < 0.06; if (top) { floating.popover = 'manual'; floating.showPopover(); }
			const arrow = document.createElement('div'); arrow.style.cssText = `position:absolute;width:${int(4, 20)}px;height:${int(4, 20)}px`; floating.append(arrow);
			for (const el of boxes) { el.scrollLeft = int(-200, 300); el.scrollTop = int(0, 300); } window.scrollTo(int(0, 200), int(0, 200));
			for (let n = 0; n < 6; n++) {
				const strategy = pick('absolute', 'fixed'), placement = pick(...all); floating.style.position = strategy; floating.style.left = floating.style.top = '0'; floating.style.margin = '0';
				const place = maybe(0.15, () => ({rect: {x: int(-50, 900) + 0.5, y: int(-50, 700), width: int(0, 90), height: int(0, 40)}, contextElement: maybe(0.5, () => reference, undefined)}));
				const over = () => ({...maybe(0.7, () => ({padding: pick(int(0, 24), {top: int(0, 40), left: 8})})), ...maybe(0.12, () => ({boundary: pick(pick(...boxes), {x: 20, y: 30, width: 500, height: 400})})), ...maybe(0.1, () => ({rootBoundary: pick('document', 'layoutViewport')})), ...maybe(0.07, () => ({altBoundary: true}))});
				const o = {placement, strategy, offset: maybe(0.8, () => ({mainAxis: int(-5, 20), crossAxis: pick(0, int(-10, 10)), alignmentAxis: maybe(0.2, () => int(-9, 9))})),
					flip: maybe(0.7, () => ({...over(), ...maybe(0.15, () => ({mainAxis: false})), ...maybe(0.25, () => ({crossAxis: pick(false, 'alignment')})), ...maybe(0.15, () => ({fallbackPlacements: [pick(...all), pick(...all)]})), ...maybe(0.15, () => ({fallbackStrategy: 'initialPlacement'})), ...maybe(0.25, () => ({fallbackAxisSideDirection: pick('start', 'end')})), ...maybe(0.15, () => ({flipAlignment: false}))})),
					shift: maybe(0.7, () => ({...over(), ...maybe(0.15, () => ({mainAxis: false})), ...maybe(0.35, () => ({crossAxis: true})), limit: maybe(0.25, () => ({offset: {mainAxis: int(-5, 9), crossAxis: int(-5, 9)}, ...maybe(0.2, () => ({crossAxis: false})), ...maybe(0.2, () => ({mainAxis: false}))}))})),
					shiftFirst: rnd() < 0.15, size: maybe(0.35, over), arrow: maybe(0.6, () => ({element: arrow, padding: int(0, 12)})), hide: maybe(0.3, over)};
				const from = place ? {getBoundingClientRect: () => { const r = place.rect; return {...r, left: r.x, top: r.y, right: r.x + r.width, bottom: r.y + r.height}; }, contextElement: place.contextElement} : reference;
				const [f, s] = [o.flip && lib.flip(o.flip), o.shift && lib.shift({...o.shift, ...(o.shift.limit && {limiter: lib.limitShift(o.shift.limit)})})];
				const middleware = [o.offset && lib.offset(o.offset), ...(o.shiftFirst ? [s, f] : [f, s]), o.size && lib.size({...o.size, apply({availableWidth: w, availableHeight: h, elements}) { Object.assign(elements.floating.style, {maxWidth: Math.max(20, w) + 'px', maxHeight: Math.max(20, h) + 'px'}); }}), o.arrow && lib.arrow(o.arrow), o.hide && lib.hide(o.hide), o.hide && lib.hide({...o.hide, strategy: 'escaped'})];
				const reset = () => { floating.style.maxWidth = floating.style.maxHeight = ''; };
				reset(); const r = await lib.computePosition(from, floating, {placement, strategy, middleware}); const d = r.middlewareData;
				const want = [r.x, r.y, r.placement, d.shift?.x ?? null, d.shift?.y ?? null, d.arrow?.x ?? null, d.arrow?.y ?? null, d.arrow?.centerOffset ?? null, !!d.hide?.referenceHidden, !!d.hide?.escaped];
				reset(); const got = Array.from(t.place(place ?? reference, floating, o)); compared++; seen[r.placement] = (seen[r.placement] ?? 0) + 1;
				if (want.some((v, i) => (typeof v === 'number' ? !(Math.abs(v - got[i]) <= 0.01) : v !== got[i]))) wrong.push({page, n, top, got, want, o: {...o, arrow: !!o.arrow}});
			}
		}
		main.replaceChildren(); document.documentElement.removeAttribute('style'); document.body.removeAttribute('style'); document.documentElement.removeAttribute('dir'); window.scrollTo(0, 0);
		return {compared, wrong: wrong.length, first: wrong.slice(0, 3), placements: Object.keys(seen).length};
	});
	is(report.first, [], `${report.wrong} of ${report.compared} differ`); is(report.placements, 12); console.log(`     ${report.compared} places compared`);
}, {page: false});

await oracle('placing');
/** Runs `steps` on the page `name` of the present window and of the new one: after each, elements, place, focus and log must agree.
 * What moves is compared by `moving`; here opacity and transform are left out. */
const both = (name, steps, {shown = name, has = ''} = {}) => test(name, async () => {
	const run = async who => { const seen = []; await page.mouse.move(900, 600);
		await page.evaluate(([who, name]) => { document.documentElement.className = 'window-focused'; window[who].show(name, document.querySelector('main')); }, [who, shown]);
		for (const [what, step, wait = 60] of steps) { await step?.(who); await page.waitForTimeout(wait);
			seen.push([what, await page.evaluate(who => { const ids = {}, plain = text => text.replace(/___\w+/g, '').replace(/(Large) Tooltip.module__tooltipContent/g, '$1').replace(/_r_\w+?_|:r\w+:/g, id => ids[id] ??= 'id' + Object.keys(ids).length);
				const html = node => { if (node.nodeType !== 1) return node.nodeValue; if (node.localName === 'script') return '';
					const attrs = [...node.attributes].filter(a => a.name !== 'value' && !(/^(class|style)$/.test(a.name) && !a.value)).map(a => `${a.name}="${a.name !== 'style' ? plain(a.value) : [...node.style].filter(p => !/^(opacity|transform|will-change)/.test(p)).sort().map(p => p + ':' + node.style.getPropertyValue(p)).join(';')}"`).sort().join(' ');
					return `<${node.localName} ${attrs}>${[...node.childNodes].map(html).join('')}</>`; };
				const active = document.activeElement; return [window[who].take_log(), window[who].popout_facts(), html(document.body), 'focus ' + (active?.id ? plain(active.id) : active?.className || active?.localName)]; }, who)]); }
		await page.evaluate(who => window[who].clear(), who); await page.waitForTimeout(30);
		await page.evaluate(() => { document.querySelectorAll('body > :not(main, script)').forEach(e => e.childNodes.length || e.remove()); document.activeElement?.blur(); document.body.removeAttribute('style'); }); return seen; };
	const [want, got] = [await run('o'), await run('t')];
	if (has && !JSON.stringify(want).includes(has)) throw Error('the steps never show ' + has);
	want.forEach(([what, value], n) => { const [a, b] = [got[n][1], value].map(v => v.join(' | ')); if (a === b) return;
		let i = 0; while (a[i] === b[i]) i++; i = Math.max(0, i - 160); throw Error(`${name}: ${what}\n got  ${a.slice(i, i + 500)}\n want ${b.slice(i, i + 500)}`); }); }, {page: false});
const over = (id, x = 0.5, y = 0.5) => async () => { const r = await page.evaluate(id => { const {x, y, width, height} = document.querySelector(id)?.getBoundingClientRect() ?? new DOMRect(900, 600); return {x, y, width, height}; }, id); await page.mouse.move(r.x + r.width * x, r.y + r.height * y); };
const away = () => page.mouse.move(900, 600), focus = id => () => page.focus(id), blur = () => page.evaluate(() => document.activeElement.blur());
const press = id => () => page.evaluate(id => document.querySelector(id).click(), id);
const call = (name, ...args) => who => page.evaluate(([who, name, args]) => window[who][name](...args), [who, name, args]);

await both('tooltips', [['start'], ['over a', over('#a')], ['longer', press('#longer'), 100], ['away', away], ['cold', undefined, 350], ['over b', over('#b')], ['b waited', undefined, 260], ['c at once', over('#c')], ['d flips', over('#d')], ['e has nothing', over('#e')],
	['cold again', away, 350], ['b waits again', over('#b'), 100], ['left too early', away, 300], ['over a again', over('#a'), 100], ['clicked', () => page.mouse.down().then(() => page.mouse.up())], ['still there', over('#a', 0.7)], ['away', away], ['back', over('#a')],
	['scrolled', () => page.mouse.wheel(0, 20), 200], ['away', away], ['back after scrolling', over('#a')], ['disabled', press('#disable'), 100], ['away', away], ['enabled', press('#disable')]], {has: 'made'});
await both('tooltips-focus', [['mouse mode', focus('#a')], ['blur', blur], ['keyboard', call('set_keyboard_mode', true)], ['focus a', focus('#a')], ['escape', () => page.keyboard.press('Escape')], ['focus b', focus('#b')], ['b waited', undefined, 300], ['also over a', over('#a')], ['away', away],
	['menu', call('set_menu_open', true)], ['menu closed', call('set_menu_open', false)], ['focus d', focus('#d')], ['mode ends', call('set_keyboard_mode', false)], ['over d', over('#d')], ['window left', () => page.evaluate(() => { document.documentElement.className = ''; window.dispatchEvent(new Event('fluxer-window-hover-controls-change')); })], ['over a, not focused', over('#a')]], {shown: 'tooltips'});
await both('hovers', [['start'], ['over a', over('#a'), 100], ['waited', undefined, 200], ['on the way', over('#a', 1.05), 200], ['inside', over('#inside'), 250], ['down', over('#inside', 0.5, 1.5), 100], ['closed', undefined, 200], ['cold', undefined, 350],
	['again', over('#a'), 300], ['other side', over('#a', -0.5), 250], ['cold', away, 350], ['once more', over('#a'), 300], ['wheel', async () => { await page.evaluate(() => document.dispatchEvent(new Event('scroll'))); }], ['away', away], ['keyboard', call('set_keyboard_mode', true)], ['focus', focus('#a')], ['blur', blur, 100]], {has: 'open'});
const key = name => () => page.keyboard.press(name), tabs = [1, 2, 3, 4, 5].map(n => ['tab ' + n, key('Tab')]), back = [1, 2].map(n => ['back ' + n, key('Shift+Tab')]);
await both('dialogs', [['start'], ['focus x', focus('#x')], ['open x', key('Enter')], ...tabs, ...back, ['open inner', async () => { await page.focus('#x-in'); await page.keyboard.press('Enter'); }], ...tabs, ['escape', key('Escape')], ['escape again', key('Escape')],
	['mouse on x', () => page.mouse.click(20, 90)], ['open x', press('#x')], ['press outside', () => page.mouse.click(700, 500)], ['closed', undefined],
	['open y', async () => { await page.focus('#y'); await page.keyboard.press('Space'); }], ...tabs, ...back, ['closes itself', press('#y-2')], ['open y', press('#y')], ['hidden dismiss', press('.over > div button, .over > button')],
	['open z', async () => { await page.focus('#z'); await page.keyboard.press('Enter'); }], ['tab', key('Tab')], ['focus lost', blur], ['escape', key('Escape')],
	['tooltip', over('#tip')], ['focus in portal', focus('[role=tooltip] button')], ['and out', focus('#outside')], ['and in', focus('[role=tooltip] button')], ['away', away]], {has: 'inert'});
const facts = call('popout_facts'), at = (x, y) => () => page.mouse.click(x, y);
await both('popouts', [['start', call('init')], ['over a', over('#a')], ['click a', at(320, 115), 400], ['tab', key('Tab')], ['sub', press('#a-more'), 330], ['escape', key('Escape'), 330], ['escape', key('Escape'), 330],
	['focus a', focus('#a')], ['arrow', key('ArrowUp'), 330], ['down', key('ArrowDown')], ['drag', press('#a-drag')], ['resize', () => page.setViewportSize({width: 990, height: 700}), 100], ['drop', press('#a-drop'), 100], ['back', () => page.setViewportSize({width: 1000, height: 700}), 100], ['own close', press('#a-1'), 330], ['window'],
	['enter', async () => { await page.focus('#b'); await page.keyboard.press('Enter'); }, 100], ['typed', () => page.keyboard.type('hi')], ['outside', at(800, 600), 100], ['selected', async () => { await page.mouse.dblclick(420, 110); }, 100], ['b again', press('#b'), 100], ['b again', press('#b'), 100],
	['over c', over('#c'), 60], ['waited', undefined, 300], ['into c', over('#c-in'), 350], ['away', away, 200], ['gone', undefined, 400], ['click c', press('#c'), 250], ['another', press('#a'), 400], ['backdrop', at(800, 600), 400],
	['shift', async () => { await page.keyboard.down('Shift'); await page.mouse.click(620, 415); await page.keyboard.up('Shift'); }], ['d', at(620, 415), 330], ['keyboard', call('set_keyboard_mode', true)], ['escape', key('Escape'), 330], ['d', at(620, 415), 330], ['its button goes', press('#gone'), 400],
	['a and c', press('#a'), 330], ['c', press('#c'), 330], ['all', call('close_popouts'), 200]], {has: 'opens'});
