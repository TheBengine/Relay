// Which of these stay green tells whether the Rust side does what the library did.
import {test, is, page} from './harness.mjs';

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
			main.replaceChildren(); document.documentElement.style.cssText = ''; document.body.style.cssText = '';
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
		main.replaceChildren(); document.documentElement.style.cssText = ''; document.body.style.cssText = ''; document.documentElement.removeAttribute('dir'); window.scrollTo(0, 0);
		return {compared, wrong: wrong.length, first: wrong.slice(0, 3), placements: Object.keys(seen).length};
	});
	is(report.first, [], `${report.wrong} of ${report.compared} differ`); is(report.placements, 12); console.log(`     ${report.compared} places compared`);
}, {page: false});
