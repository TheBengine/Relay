// Runs the same steps on a page of the present window's code and on ours, and compares what is there after each.
import {test, is, page, oracle, open} from './harness.mjs';

const state = who => { const html = node => { if (node.nodeType === 3) return node.nodeValue; if (node.nodeType !== 1) return '';
		const attrs = [...node.attributes].filter(a => !(a.name === 'class' && !a.value)).map(a => `${a.name}="${a.value.replace(/___\w+/g, '')}"`).sort().join(' ');
		return `<${node.localName} ${attrs}>${[...node.childNodes].map(html).join('')}</>`; };
	const root = document.documentElement;
	return {log: window[who].take_log(), html: html(document.body), root: html(root.cloneNode()), focus: document.activeElement?.id, keyboard: window[who].keyboard_active(), stored: Object.fromEntries(Object.entries(localStorage).sort())}; };
/** Two frames later, so that effects and what they caused are done. */
const settle = () => page.evaluate(() => new Promise(r => setTimeout(() => setTimeout(r, 24), 4)));

/** `steps`: `[name, async who => answer]`. `has`: what the present window must show somewhere, so that a test that does nothing fails.
 *  `only`: which lines of the log count. `css`, `stored`: style sheet and storage of the page. Each side gets a new page, as ids count from the start. */
export const both = (name, steps, {shown = name, has = [], only = /./, css = '', stored = {}} = {}) => test(name, async () => {
	const run = async who => { await page.evaluate(stored => { localStorage.clear(); for (const [k, v] of Object.entries(stored)) localStorage.setItem(k, v); }, stored);
		await open(); if (who === 'o') await oracle('dragging'); const seen = [];
		await page.evaluate(([who, name, css]) => { document.head.append(Object.assign(document.createElement('style'), {textContent: css})); window[who].show(name, document.querySelector('main')); }, [who, shown, css]);
		for (const [what, step] of [['start'], ...steps]) { const answer = await step?.(who); await settle(); seen.push([what, answer ?? null, await page.evaluate(state, who)]); }
		await page.evaluate(who => window[who].clear(), who); await settle(); seen.push(['cleared', null, await page.evaluate(state, who)]); return seen; };
	// React renders a component's children before its next brother, ours all of one depth first: the order within one render is
	// not compared. And ours leaves a component alone whose props stayed the same.
	const tidy = text => { const lines = text.split('\n').map(line => line.trim()).filter(line => line && only.test(line)); let from = 0;
		for (let n = 0; n <= lines.length; n++) if (!lines[n]?.startsWith('render ')) { lines.splice(from, n - from, ...lines.slice(from, n).sort()); from = n + 1; }
		return lines.filter((line, n) => line !== lines[n - 1]); };
	const [want, got] = [await run('o'), await run('t')]; for (const [, , state] of [...want, ...got]) state.log = tidy(state.log);
	if (process.env.SHOW) console.log(JSON.stringify(want, null, 1));
	for (const part of has) if (!JSON.stringify(want).includes(part)) throw Error('the steps never show ' + part);
	want.forEach(([what, answer, state], n) => { is(got[n][1], answer, what + ': answer'); for (const key of Object.keys(state)) same(got[n][2][key], state[key], `${what}: ${key}`); }); }, {page: false});
const same = (got, want, what) => { if (typeof got !== 'string' || got === want) return is(got, want, what); let at = 0; while (got[at] === want[at]) at++; is(got.slice(at - 80, at + 200), want.slice(at - 80, at + 200), what); };
export const press = key => [key, () => page.keyboard.press(key)];
