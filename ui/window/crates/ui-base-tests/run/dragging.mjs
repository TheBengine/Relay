// Which of these stay green tells whether the Rust side does what react-dnd and its backends do.
import {test, is, page, oracle, open} from './harness.mjs';

/** Runs `steps` on the page `name` of the original (`o`) and of ours (`t`), each in a new page: numbers of handlers count from the start. */
const both = (name, steps, {shown = name, has = [], only = /./} = {}) => test(name, async () => {
	const run = async who => { await open(); if (who === 'o') await oracle('dragging'); const seen = [];
		await page.evaluate(([who, name]) => { document.querySelector('main').style.cssText = 'display:block'; window[who].show(name, document.querySelector('main')); }, [who, shown]);
		for (const [what, step] of [['start'], ...steps]) { const answer = await step?.(who); await page.evaluate(() => new Promise(r => setTimeout(() => setTimeout(r, 24), 4)));
			seen.push([what, answer ?? null, await page.evaluate(who => ({log: window[who].take_log(), html: document.body.innerHTML.replace(/min-height: 20px; |<!--.*?-->/g, ''),
				focus: document.activeElement?.id, keyboard: window[who].keyboard_active()}), who)]); }
		await page.evaluate(who => window[who].clear(), who); await page.waitForTimeout(5);
		seen.push(['cleared', null, {log: await page.evaluate(who => window[who].take_log(), who)}]); return seen; };
	// React renders a component's children before its next brother, ours all of one depth first: the order within one render is not compared.
	const tidy = text => { const lines = text.split('\n').map(line => line.trim()).filter(line => line && only.test(line)); let from = 0;
		for (let n = 0; n <= lines.length; n++) if (!lines[n]?.startsWith('render ')) { lines.splice(from, n - from, ...lines.slice(from, n).sort()); from = n + 1; }
		return lines.filter((line, n) => line !== lines[n - 1]); }; // and ours leaves a component alone whose props stayed the same
	const [want, got] = [await run('o'), await run('t')]; for (const [, , state] of [...want, ...got]) state.log = tidy(state.log);
	if (process.env.SHOW) console.log(JSON.stringify(want, null, 1));
	for (const part of has) if (!JSON.stringify(want).includes(part)) throw Error('the steps never show ' + part);
	want.forEach(([what, answer, state], n) => { is(got[n][1], answer, what + ': answer'); for (const key of Object.keys(state)) is(got[n][2][key], state[key], `${what}: ${key}`); }); }, {page: false});

/** One DragEvent at an element, `at` from its corner; all events of a drag share a DataTransfer. Answers what the browser would go by. */
const fire = (type, id, {at = [5, 5], alt = false, fresh = false, files} = {}) => [`${type} ${id}`, () => page.evaluate(([type, id, at, alt, fresh, files]) => {
	if (fresh || type === 'dragstart' || !window.dt) window.dt = new DataTransfer();
	if (files) for (const name of files) window.dt.items.add(new File(['x'], name));
	const node = id === 'body' ? document.body : document.getElementById(id), box = node.getBoundingClientRect();
	const images = []; window.dt.setDragImage = (image, x, y) => images.push([image.id || image.src, Math.trunc(x), Math.trunc(y)]);
	const e = new DragEvent(type, {bubbles: true, cancelable: type !== 'dragend', composed: true, clientX: Math.round(box.x + at[0]), clientY: Math.round(box.y + at[1]), altKey: alt, dataTransfer: window.dt});
	node.dispatchEvent(e);
	return [e.defaultPrevented, e.dataTransfer.dropEffect, [...e.dataTransfer.types], images];
}, [type, id, at, alt, fresh, files])];
const move = (from, to, more) => [fire('dragenter', to, more), ...(from ? [fire('dragleave', from, more)] : []), fire('dragover', to, more)];
const idle = ms => ['wait', () => page.waitForTimeout(ms)];
const press = key => [key, () => page.keyboard.press(key)];
const focus = id => ['focus ' + id, () => page.evaluate(id => { const node = document.getElementById(id); node.tabIndex = 0; node.focus(); }, id)];

const mouse = [fire('dragstart', 'a'), fire('dragenter', 'a'), fire('dragover', 'a'), fire('dragover', 'a', {at: [9, 14]}), ...move('a', 'b'), ...move('b', 'c'), ...move('c', 'outer', {alt: true}), ...move('outer', 'other', {alt: true}),
	fire('dragover', 'other', {at: [30, 8], alt: true}), fire('drop', 'other'), fire('dragend', 'a'),
	fire('dragstart', 'b', {at: [60, 12]}), ...move(null, 'c'), fire('drop', 'c'), fire('dragend', 'b'), // the target around answers nothing
	fire('dragstart', 'c'), ...move(null, 'locked'), ...move('locked', 'body'), fire('drop', 'body'), fire('dragend', 'c'),
	fire('dragstart', 'c'), ...move(null, 'a'), fire('dragend', 'c'), // called off
	fire('dragstart', 'locked'), fire('dragover', 'a'), // may not be dragged
	fire('dragstart', 'other'), ...move(null, 'other'), fire('dragstart', 'a'), fire('dragend', 'a'), // a drag whose end was missed
	fire('dragstart', 'outer', {at: [380, 5]}), ...move(null, 'a'), fire('drop', 'a'), fire('dragend', 'outer')];
await both('mouse', mouse, {has: ['drop other a', 'copy:other', 'move:c', 'end c c', 'data:image/gif']});
await both('only_html5', mouse.slice(0, 30));
await both('keyboard', [focus('a'), press('Control+d'), press('ArrowDown'), press('ArrowDown'), press('ArrowDown'), press('ArrowUp'), press('ArrowUp'), press('Enter'), idle(300),
	focus('b'), press('Control+d'), press('ArrowDown'), press('Escape'), focus('locked'), press('Control+d'), press('ArrowDown'), focus('other'), press('Control+d'), press('ArrowUp'), press('Space'),
	focus('c'), press('Meta+d'), ['mouse again', () => page.mouse.click(300, 60)], ...mouse.slice(0, 13)], {has: ['Picked up', '"keyboard":true', 'drag-previewer', 'Dropped', 'Stopped dragging']});
await both('going', [fire('dragstart', 'going'), idle(80), fire('dragenter', 'stays'), fire('dragover', 'stays'), idle(1100), ['mouse moves', () => page.mouse.move(300, 300)], ['more', () => page.mouse.move(310, 300)],
	fire('dragstart', 'stays'), fire('dragend', 'stays')], {has: ['end going'], only: /^(?!render)/});
const file = {files: ['a.txt', 'b.png'], fresh: true};
await both('files', [fire('dragenter', 'files', file), fire('dragover', 'files'), fire('dragleave', 'files'), fire('dragenter', 'files', file), fire('dragenter', 'body'), fire('dragleave', 'files'), fire('dragover', 'body'), fire('dragenter', 'files'), fire('dragleave', 'body'),
	fire('dragover', 'files'), fire('drop', 'files'), fire('dragover', 'files')], {has: ['files a.txt,b.png']});
// The browser's own drag. How often it tells of it depends on the time, so only what comes once is compared.
const to = (id, x = 30) => async () => { const at = await page.locator('#' + id).boundingBox(); await page.mouse.move(at.x + x, at.y + 10, {steps: 3}); };
await both('real_mouse', [['at a', to('a')], ['down', () => page.mouse.down()], ['drags', to('a', 50)], idle(60), ['over other', to('other')], idle(60), ['up', () => page.mouse.up()], idle(60)],
	{shown: 'mouse', has: ['drop other a', 'end a a'], only: /^(begin|drop|end)/});

// Frames come when the test says so: how far it scrolls depends on their times.
const frames = ['own frames', () => page.evaluate(() => { let all = new Map(), id = 0, time = 0; window.requestAnimationFrame = f => { all.set(++id, f); return id; }; window.cancelAnimationFrame = id => all.delete(id);
	window.frame = by => { time += by; const now = [...all]; for (const [id, f] of now) if (all.delete(id)) f(time); }; })];
const run = (count, by = 16) => [`${count} frames`, () => page.evaluate(async ([count, by]) => { const s = document.querySelector('#scroll'), seen = [];
	for (let n = 0; n < count; n++) { frame(by); await new Promise(r => setTimeout(r, 1)); seen.push([s.scrollTop, s.scrollLeft]); } return seen; }, [count, by])];
const at = (x, y) => fire('dragover', 'scroll', {at: [x, y]});
for (const [name, x, y] of [['scroll_down', 0, 1], ['scroll_across', 1, 0]]) { const near = by => at(20 + by * x, 20 + by * y);
	await both(name, [frames, fire('dragstart', 'a'), run(1), near(100), run(3), near(230), run(6), run(4, 50), near(276), run(12), near(-30), run(5), near(-100), run(3),
		fire('dragover', 'row3'), run(2), fire('dragover', 'row4', {at: [5, 35]}), run(2), fire('dragover', 'row4', {at: [5, 25]}), run(2), ['resize', () => page.evaluate(() => { document.querySelector('#scroll').style.cssText += ';height: 200px; width: 200px'; })], near(170), run(5), ['missed end', () => page.mouse.click(500, 500)], run(2)], {has: ['after', '"end a a']}); }
