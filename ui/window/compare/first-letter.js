// Does a letter get lost when somebody types at once after a click or a shortcut?
//   node first-letter.js --base http://127.0.0.1:53101 [--who Alex] [--seconds 60] [--slow 4] [--only search] [--seed 1]
// `--slow 4` gives the page a processor four times slower. Run it against both windows and compare the counts.
// What the page saw is written down for the first three losses of each kind.
const {open} = require('./rig/lib.js');
const {helpers: H, screens} = require('./screens.js');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const slow = +arg('slow', 4), only = arg('only', ''), end = Date.now() + arg('seconds', 60) * 1000;
let seed = +arg('seed', 1) * 7919;
const below = n => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return (seed >>> 8) % n; };
const some = (p, ms) => p.waitForTimeout(below(ms)), maybe = () => below(2) === 1;
const SEARCH = '[data-flx="channel.message-search-bar.message-search-bar.input.text"]', EDIT = '[data-message-id] [contenteditable=true]';
const search = p => p.locator(SEARCH).first();
const empty = async (p, field) => { await field.click(); await p.keyboard.press('Control+A'); await p.keyboard.press('Delete'); await some(p, 150); };
const away = async p => { for (let i = 0; i < 3; i++) await p.keyboard.press('Escape'); if (maybe()) await p.evaluate(() => document.activeElement?.blur()); };
const visit = async p => { if (maybe()) { await H.item(p, 'planning').click(); await some(p, 300); } await H.item(p, 'general').click(); await some(p, 900); };
const kinds = {
	'search/click': {before: async p => { await visit(p); await empty(p, search(p)); if (maybe()) await away(p); if (maybe()) await visit(p); }, go: async p => { await search(p).click(); if (maybe()) await some(p, 700); }, field: search,
		after: async p => { if (maybe()) { await p.keyboard.press('Enter'); await some(p, 900); } }},
	'search/shortcut': {before: async p => { await visit(p); await empty(p, search(p)); await away(p); }, go: p => p.keyboard.press('Control+F'), field: search},
	'message/click': {before: async p => { await empty(p, H.editor(p)); await away(p); }, go: p => H.editor(p).click(), field: H.editor},
	'message/unfocused': {before: async p => { await empty(p, H.editor(p)); await p.evaluate(() => document.activeElement?.blur()); }, go: async () => {}, field: H.editor},
	'message/after-channel': {before: async p => { await empty(p, H.editor(p)); await H.item(p, 'planning').click(); await some(p, 600); await empty(p, H.editor(p)); }, go: async p => { await H.item(p, 'general').click(); if (maybe()) await some(p, 300); }, field: H.editor},
	switcher: {before: away, go: p => p.keyboard.press('Control+K'), field: p => p.locator('[data-flx^="search.quick-switcher"] input, input[data-flx^="search.quick-switcher"]').first()},
	edit: {before: async p => { await away(p); await empty(p, H.editor(p)); }, go: p => p.keyboard.press('ArrowUp'), field: p => p.locator(EDIT).first()},
};
const record = () => {
	const seen = window.seen = [], shown = () => { const e = document.activeElement; return (e?.dataset?.flx || e?.nodeName || '').slice(-28) + ' "' + (e?.value ?? (e?.isContentEditable ? e.textContent : '')) + '"'; };
	const note = text => { const s = getSelection(); seen.push(`${Math.round(performance.now())} ${text} | ${shown()} ${s.anchorNode?.nodeName} ${s.anchorOffset} ${s.focusOffset}`); if (seen.length > 120) seen.shift(); };
	for (const kind of ['keydown', 'beforeinput', 'input', 'focusin', 'focusout', 'selectionchange', 'pointerdown', 'click']) addEventListener(kind, e => note(`${kind} ${e.key || e.inputType || ''} ${e.data || ''}`), true);
	new MutationObserver(all => { if (all.some(one => one.target.parentElement?.closest('[contenteditable=true]'))) note('changed'); }).observe(document, {subtree: true, childList: true, characterData: true});
};
(async () => {
	const p = await open(arg('who', 'Alex'), +new URL(arg('base', 'http://127.0.0.1:53101')).port, {len: 300}); p.setDefaultTimeout(8000);
	await screens['start/encryption-accepted'](p, {}).catch(() => {});
	await H.channel(p, 'general'); await H.editor(p).click(); await p.keyboard.type('mine to edit '); await p.keyboard.press('Enter'); await p.waitForTimeout(1200);
	await p.evaluate(record);
	const cdp = await p.context().newCDPSession(p); await cdp.send('Emulation.setCPUThrottlingRate', {rate: slow});
	const names = Object.keys(kinds).filter(n => only.split(',').some(o => n.startsWith(o))), counts = Object.fromEntries(names.map(n => [n, {tried: 0, lost: 0, failed: 0, got: {}}]));
	for (let i = 0; Date.now() < end; i++) {
		const name = names[i % names.length], kind = kinds[name], count = counts[name];
		try {
			await kind.before(p); await some(p, 200); await p.evaluate(() => { seen.length = 0; });
			await kind.go(p); await p.keyboard.type('snacks'); await p.waitForTimeout(150);
			const got = await kind.field(p).evaluate(e => (e.value ?? e.innerText).replace(/[\u200b\ufeff\n]/g, ''));
			count.tried++;
			if (!got.endsWith('snacks')) { count.lost++; count.got[got] = (count.got[got] || 0) + 1; if (count.lost <= 3) console.log(`LOST ${name} ${JSON.stringify(got)}\n  ` + (await p.evaluate(() => seen)).join('\n  ')); }
			await kind.after?.(p);
		} catch (e) { count.failed++; if (count.failed < 3) console.log(`failed ${name}: ${e.message.slice(0, 200)}`); await away(p).catch(() => {}); }
	}
	for (const n of names) console.log(`COUNT ${arg('who', 'Alex')} slow ${slow} ${n.padEnd(22)} lost ${counts[n].lost} of ${counts[n].tried}, not tried ${counts[n].failed} ${JSON.stringify(counts[n].got)}`);
	process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
