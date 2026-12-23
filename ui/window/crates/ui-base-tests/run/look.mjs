// Which of these stay green tells whether the Rust side does what the present window's own code does.
import {test, is, page, oracle} from './harness.mjs';
await oracle('look');

/** Runs `steps` on the page `name` of the present window and of the new one; both must look the same after each. */
const both = (name, steps, {root = 'main', has = ''} = {}) => test(name, async () => {
	const run = async who => { const seen = [];
		await page.evaluate(([who, name]) => window[who].show(name, document.querySelector('main')), [who, name]);
		for (const [what, step] of steps) { await step?.(who); await page.waitForTimeout(60);
			seen.push([what, await page.evaluate(([who, root]) => { const html = node => { if (node.nodeType !== 1) return node.nodeValue;
				const attrs = [...node.attributes].filter(a => a.name !== 'value' && !(a.name === 'class' && !a.value)).map(a => `${a.name}="${a.value.replace(/___\w+/g, '')}"`).sort().join(' ');
				return `<${node.localName} ${attrs}>${[...node.childNodes].map(html).join('')}</>`; };
				return [window[who].take_log(), html(document.querySelector(root))]; }, [who, root])]); }
		await page.evaluate(who => window[who].clear(), who); await page.waitForTimeout(20); return seen; };
	const [want, got] = [await run('o'), await run('t')];
	if (!JSON.stringify(want).includes(has)) throw Error('the steps never show ' + has);
	want.forEach(([what, value], n) => is(got[n][1], value, what)); }, {page: false});
const focus = id => () => page.focus('#' + id), click = id => () => page.click('#' + id);

await both('focus_ring', [
	['start'], ['focus a', focus('a')], ['wider', () => page.evaluate(() => document.querySelector('#wide').dispatchEvent(new MouseEvent('click', {bubbles: true})))],
	['focus b', focus('b')], ['focus c', focus('c')], ['focus d', focus('d')], ['out', click('enabled')], ['a, not enabled', focus('a')], ['enabled again', click('enabled')],
	['forced', click('focused')], ['not forced', click('focused')], ['a and off', async () => { await page.focus('#a'); await page.evaluate(() => document.querySelector('#enabled').dispatchEvent(new MouseEvent('click', {bubbles: true}))); }],
	['named', () => page.focus('#named')]], {has: 'class=\\"FocusRing.module__focusRing mine'});
