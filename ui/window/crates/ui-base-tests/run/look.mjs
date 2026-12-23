// Which of these stay green tells whether the Rust side does what the present window's own code does.
import {test, is, page, oracle, open} from './harness.mjs';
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

const act = (...all) => all.map(what => [what, who => page.evaluate(([who, what]) => window[who].act(what), [who, what])]);
await both('jump', [...act('tabbable', 'outside', 'next', 'next', 'next', 'next', 'next', 'previous', 'previous', 'previous', 'messages', 'user-area'), ['m2', focus('m2')], ...act('next', 'previous', 'menu'),
	['c1', focus('c1')], ...act('menu', 'say'), ['later', () => page.waitForTimeout(120)], ['nothing', () => page.evaluate(() => document.activeElement.blur())], ...act('menu', 'lost', 'previous')]);

/** Starts each side anew with `stored` in the page's storage, calls `f(...)` of it for each of `calls`, and compares answers, storage and <html>. */
const stores = (name, f, stored, calls, from = '') => test(name, async () => {
	const run = async who => { await page.evaluate(stored => { localStorage.clear(); for (const [k, v] of Object.entries(stored)) localStorage.setItem(k, typeof v === 'string' ? v : JSON.stringify(v)); }, stored);
		await open(); if (who === 'o') await oracle('look'); const seen = [];
		for (const call of calls) seen.push([call, await page.evaluate(async ([who, f, call]) => {
			if (call === 'elsewhere') { const other = document.createElement('iframe'); document.body.append(other); for (const [k, v] of Object.entries({'Accessibility:zoomLevel': '1.5', 'Accessibility:motion': '{"syncReducedMotionWithSystem":false,"reducedMotionOverride":true}', 'Accessibility:showNeko:7': 'true'})) other.contentWindow.localStorage.setItem(k, v);
				await new Promise(r => setTimeout(r, 50)); other.remove(); call = {}; }
			const answer = window[who][f](JSON.stringify(call)); await new Promise(r => setTimeout(r, 5)); const html = document.documentElement.cloneNode();
			return [answer, Object.fromEntries(Object.entries(localStorage).sort()), html.outerHTML]; }, [who, f, call])]);
		return seen; };
	const [want, got] = [await run('o'), await run('t')]; await open();
	want.forEach(([call, value], n) => is(got[n][1], value, JSON.stringify(call))); }, {page: false});
const all = [{}, {fontSize: 100, messageGutter: -4, saturationFactor: 3, ttsRate: 0.01}, {messageGroupSpacing: 80}, {zoomLevel: 1.234}, {larger: true}, {larger: false}, {larger: false}, {zoomLevel: 7}, {larger: true},
	{reducedMotionOverride: true}, {syncReducedMotionWithSystem: false}, {reducedMotionOverride: null}, {customThemeCss: '  '}, {customThemeCss: 'a { b: "c\\d\n" }'}, {synced: {customThemeCss: 'x{}'}}, {customThemeCssSyncAcrossDevices: true},
	{synced: {customThemeCss: 'y{}', messageGroupSpacing: 24, compactMessageGroupSpacing: null}}, {customThemeCss: null, customThemeCssSyncAcrossDevices: false}, {customThemeCssSyncAcrossDevices: true}, {showNeko: true, keepNekoStill: true}, {showVideoSeekPreviewThumbnails: true}, 'elsewhere'];
await stores('settings', 'settings', {}, all);
await stores('settings_kept', 'settings', {userId: '7', 'Accessibility:showNeko': true, 'Accessibility:zoomLevel': 1.1, 'Accessibility:motion': {syncReducedMotionWithSystem: false, reducedMotionOverride: true}, 'Accessibility:customThemeCss': '"z{}"'}, all);
await stores('settings_legacy', 'settings', {userId: '7', Accessibility: {__mps__: {version: 1}, zoomLevel: 1.5, reducedMotionOverride: true, syncReducedMotionWithSystem: false, customThemeCss: 'old{}'}}, [{}, {fontSize: 12}]);
await stores('settings_unreadable', 'settings', {userId: 'null', Accessibility: {__mps__: {version: 2}, reducedMotionOverride: true}, 'Accessibility:motion': '{', 'Accessibility:zoomLevel': '"1"', 'Accessibility:customThemeCss': '3'}, [{}, {fontSize: 12}]);
