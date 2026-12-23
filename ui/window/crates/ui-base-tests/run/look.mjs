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
	['c1', focus('c1')], ...act('menu', 'say'), ['later', () => page.waitForTimeout(120)], ['nothing', () => page.evaluate(() => document.activeElement.blur())], ...act('menu', 'lost', 'previous'), ['lost has run out', () => page.waitForTimeout(320)]]);

const key = name => [name, () => page.keyboard.press(name)], mouse = id => ['mouse ' + id, () => page.click('#' + id, {timeout: 2000})], active = ['has focus', async who => { const now = await page.evaluate(() => document.activeElement.id + ' ' + document.documentElement.className); await page.evaluate(now => document.querySelector('main').setAttribute('data-now', now), now); }];
const keyboard = [active, key('ArrowDown'), mouse('p'), key('Shift'), key('F6'), mouse('b1'), active, key('Tab'), active, key('Shift+Tab'), active, mouse('i1'), key('ArrowLeft'), key('F6'), mouse('k1'), key('End'), mouse('p'), key('Control+Home'), key('Shift+Tab'), mouse('p'), key('Tab'), active, key('Tab'), active, ['typed', () => page.fill('#box', 'x')], mouse('box'), key('Tab'), active, ['empty', () => page.fill('#box', '')],
	key('Tab'), active, mouse('d1'), ['focus d1', focus('d1')], key('Tab'), active, ['made up', () => page.evaluate(() => document.querySelector('#p').dispatchEvent(new PointerEvent('pointerdown', {bubbles: true, pointerType: 'mouse'})))],
	['window', () => page.evaluate(() => { window.dispatchEvent(new Event('focus')); })], mouse('p'), ['later', () => page.waitForTimeout(110)], mouse('p'), ['off', () => page.evaluate(() => { document.querySelector('#box').disabled = true; document.activeElement.blur(); })], key('Tab'), active,
	['settings', who => page.evaluate(async who => { window[who].settings('{"stayInteractiveWhenUnfocused":true,"syncReducedMotionWithSystem":false,"reducedMotionOverride":true}'); await window[who].themes('{"sans":true}'); }, who)], active,
	['settings back', who => page.evaluate(async who => { window[who].settings('{"stayInteractiveWhenUnfocused":false,"reducedMotionOverride":false}'); await window[who].themes('{"sans":false}'); }, who)], active];
await open(); await oracle('look'); // the present window's store keeps the mode of the test before
await both('keyboard_mode', keyboard, {has: 'message box'});
await open(); await oracle('look');
await both('keyboard_mode_auth', keyboard.slice(0, 14));
await open();

/** Starts each side anew with `stored` in the page's storage, calls `f(...)` of it for each of `calls`, and compares answers, storage and <html>. */
const stores = (name, f, stored, calls, from = '') => test(name, async () => {
	const run = async who => { await page.evaluate(stored => { localStorage.clear(); for (const [k, v] of Object.entries(stored)) localStorage.setItem(k, typeof v === 'string' ? v : JSON.stringify(v)); }, stored);
		await open(); if (who === 'o') await oracle('look'); const seen = [];
		for (const call of calls) seen.push([call, await page.evaluate(async ([who, f, call]) => {
			const answer = window[who][f](JSON.stringify(call)); await new Promise(r => setTimeout(r, 5)); const html = document.documentElement.cloneNode();
			return [answer, Object.fromEntries(Object.entries(localStorage).sort()), html.outerHTML]; }, [who, f, call])]);
		return seen; };
	const [want, got] = [await run('o'), await run('t')]; await open();
	want.forEach(([call, value], n) => is(got[n][1], value, JSON.stringify(call))); }, {page: false});
const all = [{}, {fontSize: 100, messageGutter: -4, saturationFactor: 3, ttsRate: 0.01}, {messageGroupSpacing: 80}, {zoomLevel: 1.234}, {larger: true}, {larger: false}, {larger: false}, {zoomLevel: 7}, {larger: true},
	{reducedMotionOverride: true}, {syncReducedMotionWithSystem: false}, {reducedMotionOverride: null}, {customThemeCss: '  '}, {customThemeCss: 'a { b: "c\\d\n" }'}, {synced: {customThemeCss: 'x{}'}}, {customThemeCssSyncAcrossDevices: true},
	{synced: {customThemeCss: 'y{}', messageGroupSpacing: 24, compactMessageGroupSpacing: null}}, {customThemeCss: null, customThemeCssSyncAcrossDevices: false}, {customThemeCssSyncAcrossDevices: true}, {showNeko: true, keepNekoStill: true}, {showVideoSeekPreviewThumbnails: true}];
await stores('settings', 'settings', {}, all);
await stores('settings_kept', 'settings', {userId: '7', 'Accessibility:showNeko': true, 'Accessibility:zoomLevel': 1.1, 'Accessibility:motion': {syncReducedMotionWithSystem: false, reducedMotionOverride: true}, 'Accessibility:customThemeCss': '"z{}"'}, all);
await stores('settings_legacy', 'settings', {userId: '7', Accessibility: {__mps__: {version: 1}, zoomLevel: 1.5, reducedMotionOverride: true, syncReducedMotionWithSystem: false, customThemeCss: 'old{}'}}, [{}, {fontSize: 12}]);
await stores('settings_unreadable', 'settings', {userId: 'null', Accessibility: {__mps__: {version: 2}, reducedMotionOverride: true}, 'Accessibility:motion': '{', 'Accessibility:zoomLevel': '"1"', 'Accessibility:customThemeCss': '3'}, [{}, {fontSize: 12}]);

// Another window changes settings: the present one hears of it through localStorage here, the new one from the database.
await test('settings_elsewhere', async () => {
	const values = {'Accessibility:zoomLevel': '1.5', 'Accessibility:motion': '{"syncReducedMotionWithSystem":false,"reducedMotionOverride":true}', 'Accessibility:showNeko:7': 'true', 'Accessibility:videoSeekPreviewThumbnails': 'true'};
	const run = async who => { await page.evaluate(() => { localStorage.clear(); localStorage.setItem('userId', '7'); }); await open(); if (who === 'o') await oracle('look');
		return page.evaluate(async ([who, values]) => { if (who === 't') await t.start_storage(); const now = () => window[who].settings('{"fontSize":16}'), before = now();
			const other = document.createElement('iframe'); other.src = '/'; await new Promise(r => { other.onload = r; document.body.append(other); });
			if (who === 'o') for (const [k, v] of Object.entries(values)) other.contentWindow.localStorage.setItem(k, v);
			else { const load = other.contentDocument.createElement('script'); load.type = 'module'; load.textContent = "import * as m from '/ui_base_tests.js'; await m.default(); await m.start_storage(); parent.other = m;"; other.contentDocument.body.append(load);
				while (!window.other) await new Promise(r => setTimeout(r, 10)); for (const [k, v] of Object.entries(values)) await window.other.store(k, v); }
			await new Promise(r => setTimeout(r, 80)); const html = document.documentElement.cloneNode(); return [before, now(), html.outerHTML]; }, [who, values]); };
	const [want, got] = [await run('o'), await run('t')]; is(got, want); if (want[0] === want[1]) throw Error('nothing changed'); await open(); }, {page: false});

// ---- the theme ----

/** `f(...args)` of both sides, for every one of `cases`. */
const same = (name, f, cases) => test(name, async () => { await oracle('look');
	const wrong = await page.evaluate(([f, cases]) => { for (const args of cases) { const [want, got] = [window.o[f](...args), window.t[f](...args)]; if (want !== got) return [args, got, want]; } }, [f, cases]);
	if (wrong) is(wrong[1], wrong[2], JSON.stringify(wrong[0])); }, {page: false});

let seed = 7; const random = n => { seed = (seed * 48271) % 2147483647; return seed % n; }, one = all => all[random(all.length)];
const names = ['dark', 'dark_legacy', 'coal', 'light'];
await same('brand', 'brand', [['#fff', 'dark', 1], ['#FFFFFF', 'dark', 1], ...['#000000', '#ffffff', '#808080', '#4641d9', '#ff0000', '#ffff00', '#00ffff'].flatMap(c => names.flatMap(t => [1, 0, 0.35].map(s => [c, t, s]))),
	...Array.from({length: 400}, () => ['#' + (random(0xffffff)).toString(16).padStart(6, '0'), one(names), one([1, 1, 0.5, 0.73])])]);
await same('holidays', 'holidays', Array.from({length: 800}, (_, n) => [Date.UTC(2026, 0, 1) + n * 43_200_000 + 777]));

const media = 'https://media.example/x/', id = '123456789', signed = `?ex=66aabbcc&is=00000001&hm=${'a'.repeat(64)}`;
const urls = ['data:,', 'data:image/png;base64,AA', 'DATA:Image/SVG+xml,<svg>', 'data:text/html,x', 'data:font/woff2;a', 'data:application/x-font-ttf;b', 'data:application/font-woff2,c', '#a', '#a/b', '#', '', ' #x ', 'blob:https://a/1', 'blob:https://a/2', 'BLOB:https://a/1',
	`${media}attachments/1/2/a.png`, `${media}attachments/1/2/a.png${signed}`, `${media}attachments/1/2/a.png${signed}&x=1#h`, `${media}attachments/1/2/a.png?ex=zz&hm=1`, `${media}attachments/1/a.png`, `${media}attachments/1/2//a.png`, `${media}attachments/1/2/a%2fb.png`, 'https://media.example/attachments/1/2/a.png',
	`${media}avatars/${id}/a_1.webp?size=80&quality=lossless&x=1`, `${media}avatars/0${id}/a.webp`, `${media}emojis/${id}.webp?animated=true`, `${media}emojis/x.webp`, `${media}guilds/${id}/users/${id}/banners/b.png`, `${media}guilds/${id}/users/${id}/icons/b.png`, `${media}branding/my_1-x/a.png`, `${media}branding/${'a'.repeat(129)}/a.png`, `${media}themes/1/a.png`,
	'https://u:p@media.example/x/avatars/1/a.png', 'https://trusted.example/a.png', 'https://other.example/a.png', 'http://other.example/a', 'https://localhost/a', 'https://inst.example/a', 'http://inst.example/a', 'https://fonts.gstatic.com/s/a.woff2', 'https://fonts.gstatic.com/x/a', 'https://cdn.fonts.coollabs.io/a', 'https://fonts.googleapis.com/css2?family=A', 'https://fonts.googleapis.com/icon', '//x.example/a', 'a.png', '\\68ttps://trusted.example/b\\', 'x\\0 y', 'https://trusted.example/ø(1).png'];
const quoted = u => one([`"${u}"`, `'${u}'`, u, ` ${u} `, ` "${u}" `, `"${u}`]);
const pieces = [() => `url(${quoted(one(urls))})`, () => `URL(${quoted(one(urls))})`, () => `u\\72l(${quoted(one(urls))})`, () => `image-set(${quoted(one(urls))} 1x, url(${quoted(one(urls))}) type("image/png") 2x)`, () => `image(${one(['red', quoted(one(urls))])})`, () => `cross-fade(${quoted(one(urls))}, var(--x))`, () => `src(${quoted(one(urls))})`,
	() => `@import ${one(['', 'url('])}${quoted(one(urls))}${one([';', ');', ' screen;', ' layer(x);', '{}'])}`, () => `@font-face{src:${quoted(one(urls))};src:url(${quoted(one(urls))})}`, () => '@font-face;', () => '@IMPORT', () => '@media x{', () => '}', () => 'a{b:c;', () => '/*', () => '*/', () => '/* url(x) */', () => '"', () => "'", () => '\n', () => '\\', () => '\\\n', () => '\0', () => '🦀', () => '\\1F980 ', () => '\\110000', () => '-->', () => '<!--', () => '-', () => '--x', () => '+1.5e+3px', () => '1e', () => '.5%', () => '#x', () => '#', () => '@', () => '[', () => ']', () => '(', () => ')', () => ' ', () => '\r\n', () => '\u2028', () => 'type(', () => 'blåbær:', () => '\ufeff'];
const wild = n => Array.from({length: n}, () => one(pieces)()).join('');
const policy = () => [one([media, 'https://media.example', '', 'nope']), ['blob:https://a/1'], one([[], ['https://inst.example', 'http://inst.example']]), one([[], ['https://trusted.example']])];
await same('gate', 'gate', [...urls.flatMap(u => [`a{b:url("${u}")}`, `a{b:url(${u})}`, `@import "${u}";`, `@font-face{src:url("${u}")}`].map(css => [css, media, ['blob:https://a/1'], [], ['https://trusted.example']])),
	[Array.from({length: 40}, (_, n) => `url(${media}attachments/1/${n}/a.png)`).join(' '), media, [], [], []], ...Array.from({length: 6000}, (_, n) => [wild(1 + random(12)), ...policy()])]);
await same('trustable', 'site', [...urls, ' https://a.b ', 'https://a.b:8443/x', 'https://1.2.3.4', 'https://æ.dk', 'https://a_b.dk', 'https://a.b.'].map(u => [u]));
const heads = ['@name A theme', ' * @author  Me: you ', 'Version = 2', 'tags: a, b,,c ', '@description', '* Title: x', '@summary $& and $1', 'http://x', '@desc a: b', 'My Name: no', '-', '\u00a0name:\u00a0x\u00a0'];
await same('css_tools', 'css_tools', ['', 'a{}', '/**/', '/* @name x */ a{}', ' \n/**\n * @name x\r\n * @tags a,b\n */\n\nb{}', ...Array.from({length: 200}, () => `/*${one(['*', ''])}\n${Array.from({length: 4}, () => one(heads)).join('\n')}\n*/ x{}`),
	'🦀 fluxer-theme-asset("a \\"b\\" %20c") fluxer-theme-asset( \'x\' ) url(fluxer-theme-asset://a%20b) url("fluxer-theme-asset://c") fluxer-local-file("C:\\\\a\\\\b.png") url(fluxer-local-file://C:/a b.png) fluxer-theme-asset("%")'].map(css => [css]));

await same('variables', 'variables', [[]]);
await page.route('**/x/themes/*.css', route => route.fulfill({status: route.request().method() === 'HEAD' && route.request().url().endsWith('/there.css') ? 200 : 300, headers: {'access-control-allow-origin': '*'}}));
await oracle('look');
await both('theme_exists', [['asked'], ['answered', () => page.waitForTimeout(100)]], {has: '[ready, error] error'});

const script = {jp: '6ae1020494ac24d5', sc: '96a06aa98a274c66', tc: '40e3666f2d52bfe5', kr: 'd956ee918b712bdc'};
await test('fonts', async () => {
	for (const [name, file] of Object.entries(script)) is(await page.evaluate(async file => (await (await fetch(`/web/assets/${file}.css`)).text()).match(/Fluxer Sans \w+/)?.[0], file), 'Fluxer Sans ' + name.toUpperCase(), 'the file of ' + name);
	const texts = ['abc æ é', 'Привет', '漢字', 'ひらがな', '漢字', '한국어', '🦀', '𠀀', '한자 漢'];
	await page.route('**/assets/*.css', route => route.fulfill({contentType: 'text/css', body: ''}));
	for (const language of ['en-US', 'ja', 'zh-TW', 'zh-Hant-HK', 'zh', 'ko-KR', '+ja-JP', '+da', '+zh-hk', 'jam', 'zh-CN']) for (const order of language.length > 5 || language === 'ja' ? [texts] : [[...texts].reverse()]) {
		const run = async who => { await open(); if (who === 'o') await oracle('look'); return page.evaluate(async ([who, language, texts]) => { const seen = []; for (const text of texts) { seen.push(window[who].fonts(language, [text])); await new Promise(r => setTimeout(r)); } return seen.concat(window[who].fonts(language, [''])); }, [who, language, order]); };
		const [want, got] = [await run('o'), await run('t')];
		is(got.at(-1), want.at(-1).split(',').filter(name => name && name !== 'nonlatin').map(name => `/assets/${script[name]}.css`).join(), language); }
	await page.unroute('**/assets/*.css'); await open(); }, {page: false});

// Everything the hooks put on <html> and into <head>, and what they keep and report, after each change of the settings.
const LOOK = {theme: 'dark', saturation: 1, underline: false, dim: true, select: false, font: 16, gutter: 16, spacing: 16, hdr: 'full', color: null, instanceCss: null, origins: null, enabledCss: null, css: null, media, trusted: [], revision: 0};
const shot = `${media}attachments/1/2/`;
const looks = [{}, {theme: 'light', underline: true, dim: false, select: true, hdr: 'standard'}, {font: 17, gutter: 0, spacing: 23.5}, {theme: 'coal', saturation: 0.4}, {theme: 'dark_legacy'}, {color: '#4641d9'}, {color: '#ff8800', theme: 'light'}, {color: '#ff8800', saturation: 0.5}, {color: '#ff8800', theme: 'coal'}, {color: 'red'}, {color: '#ff8800'}, {},
	{css: ' a { color: red } '}, {css: 'a { color: red }', instanceCss: ' b { color: url(https://x.example/a) } '}, {instanceCss: 'b { background: url(https://x.example/a) }', origins: ['https://y.example']}, {instanceCss: 'c{}', css: 'd{}', enabledCss: 'e{}'}, {css: 'd{}', enabledCss: '  '}, {}, {instanceCss: '  '},
	{css: 'a{b:url(https://no.example/x)} i{c:url(https://yes.example/y)}', trusted: ['https://yes.example']}, {css: `a{b:url(${shot}fresh.png)}`}, {css: `a{b:url(${shot}fresh.png)} c{d:url("${shot}plain.png")}`}, {css: 'a{b:fluxer-theme-asset("nope") url(fluxer-local-file://C:/x.png)}'}, {css: '@import "https://fonts.googleapis.com/css2?family=A"; a{}'}, {css: 'a{b:url(x', revision: 1}, {css: `html{background-color:rgb(1,2,3)}`}, {css: null}];
await test('theme', async () => {
	await page.route(/media\.example|yes\.example|googleapis|x\.example/, route => route.fulfill({contentType: 'text/css', body: ''}));
	const run = async who => { await page.evaluate(() => { localStorage.clear(); }); await open(); if (who === 'o') await oracle('look');
		await page.evaluate(who => { document.head.insertAdjacentHTML('beforeend', '<meta name="theme-color" content="x"><style id="fluxer-instance-theme-color" data-color="#123456"></style>'); document.documentElement.className = 'theme-old other'; if (who === 't') t.refresh_as_stub(); window[who].show('theme', document.querySelector('main')); }, who);
		const seen = [], see = async () => seen.push(await page.evaluate(who => [window[who].take_log().split('] ').join(']\n'), document.documentElement.cloneNode().outerHTML, [...document.head.querySelectorAll('style, meta')].map(x => x.outerHTML), Object.entries(localStorage).filter(([k]) => k !== 'Accessibility:zoomLevel').sort(), document.querySelector('main').textContent], who));
		for (const step of looks) { await page.evaluate(([who, look]) => window[who].look(JSON.stringify(look)), [who, {...LOOK, ...step}]); await page.waitForTimeout(90); await see(); }
		await page.evaluate(who => window[who].clear(), who); await page.waitForTimeout(30); await see(); return seen; };
	const [want, got] = [await run('o'), await run('t')];
	want.forEach((value, n) => value.forEach((part, k) => is(got[n][k], part, JSON.stringify(looks[n] ?? 'gone'))));
	for (const has of ['--instance-brand-primary', 'fresh.png?ex=ffffffff', 'missing[nope,C:/x.png]', 'blocked[https://no.example/x]', 'user-stylesheets']) if (!JSON.stringify(want).includes(has)) throw Error('never seen: ' + has);
	await page.unroute(/media\.example|yes\.example|googleapis|x\.example/); await open(); }, {page: false});

// The stores: old settings, choices, the library.
const theme = (name, css, more = {}) => ({id: name, name, description: '', author: '', version: '', tags: [], css, fileName: name + '.css', source: 'css_file', createdAt: 1, updatedAt: 2, ...more});
const sorted = value => { if (typeof value === 'string' && /^[[{]/.test(value)) try { return JSON.stringify(sorted(JSON.parse(value))); } catch { return value; }
	return Array.isArray(value) ? value.map(sorted) : value && typeof value === 'object' ? Object.fromEntries(Object.keys(value).sort().map(k => [k, sorted(value[k])])) : value; };
const tidy = value => JSON.parse(JSON.stringify(sorted(value)).replace(/(theme|asset)-[0-9a-f]{8}-[0-9a-f-]{27}/g, '$1-ID').replace(/((?:created|updated)At\\*":)\d{13}/g, '$1N').replace(/(exportedAt\\*":\\*")[^"\\]+/g, '$1N'));
const storesOf = (name, stored, steps, old) => test(name, async () => {
	const run = async who => { await page.evaluate(async ([stored, old]) => { localStorage.clear(); for (const [k, v] of Object.entries(stored)) localStorage.setItem(k, typeof v === 'string' ? v : JSON.stringify(v));
			await new Promise(done => { const gone = indexedDB.deleteDatabase('fluxer-theme-library'); gone.onsuccess = gone.onerror = gone.onblocked = done; });
			if (old) await new Promise(done => { const r = indexedDB.open('fluxer-theme-library', 1); r.onupgradeneeded = () => { for (const n of ['themes', 'assets', 'localFiles']) r.result.createObjectStore(n, {keyPath: 'id'}); r.result.createObjectStore('meta'); };
				r.onsuccess = () => { const all = r.result.transaction(['themes', 'meta', 'assets'], 'readwrite'); for (const one of old.themes) all.objectStore('themes').put(one); all.objectStore('meta').put(old.ids, 'enabledThemeIds'); all.objectStore('assets').put({id: 'x', name: 'x.png', mimeType: 'image/png', size: 3, data: new Blob(['abc']), createdAt: 1, updatedAt: 1}); all.oncomplete = () => { r.result.close(); done(); }; }; }); }, [stored, old]);
		await open(); if (who === 'o') await oracle('look'); const seen = [];
		for (const step of steps) seen.push(await page.evaluate(async ([who, step]) => { const answer = await window[who].themes(JSON.stringify(step)); return [JSON.parse(answer), Object.entries(localStorage).filter(([k]) => k !== 'WindowsFont' && k !== 'Accessibility:zoomLevel').sort()]; }, [who, step]));
		return seen; };
	const [want, got] = [await run('o'), await run('t')]; await open();
	want.forEach((value, n) => value.forEach((part, k) => is(tidy(got[n][k]), tidy(part), JSON.stringify(steps[n])))); }, {page: false});
await storesOf('theme_new', {}, [{start: false}, {start: true}, {pick: 'coal'}, {pick: 'system'}, {sync: false}, {pick: 'light'}, {server: 'dark_legacy'}, {sync: true}, {server: 'what'}, {server: null}, {css: 'a{}'}, {css: ' '}, {sans: true}, {remove: 'AccountTheme'}]);
await storesOf('theme_old', {theme: 'coal', Theme: {syncAcrossDevices: false, localTheme: 'light', serverTheme: 'nope'}, 'ThemeStudio:section': 'x', 'Accessibility:customThemeCss': '"k{}"'}, [{start: false}, {start: true}, {pick: 'dark'}]);
await storesOf('theme_kept', {theme: 'what', AccountTheme: '{"localTheme":"light"', 'ThemeProfiles:migrated:v1': '1'}, [{start: false}, {start: true}]);
await storesOf('theme_library', {}, [{start: true}, {disable: 'a'}, {enable: 'b'}, {enable: 'gone'}, {up: 'b'}, {enable: 'a'}, {up: 'a'}, {rename: 'b'}, {copy: 'b'}, {add: '/* @name Z\n@author q */ z{}', file: 'my-new__theme.CSS'}, {add: 'y{}', file: 'my-new__theme.css'}, {add: 'y{}', file: 'no.txt'}, {delete: 'b'}, {backup: true}, {copy: 'nope'}],
	{themes: [theme('b', ' b{} ', {linkedPath: 'C:/b.css'}), theme('a', 'a{}'), theme('c', 1)], ids: ['a', 3, 'b']});
