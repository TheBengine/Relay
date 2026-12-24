// Driving a window by clicks and telling what it sent and what it then shows, one line for each thing, so that two windows
// can be compared with diff. Used by drive-settings.js, drive-buttons.js, drive-signin.js and drive-trouble.js.
const MENU = '[id^=settings-tab-],[id^=guild-settings-tab-]';
const DIALOG = '[role=dialog]:visible,[role=alertdialog]:visible';
const QUIET = /typing|recovery-kit|\/ack|members-search|communities\.problems|page\.(error|up)|screens\.take|"ws\.(open|close|reset)"/;
const sorted = v => JSON.stringify(v, (k, x) => x && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => a < b ? -1 : 1)) : x);
// The synced preferences are a protobuf message with times in it: shown by field number, the times left out.
const proto = b => {
	const o = {}; let i = 0; const v = () => { let r = 0n, s = 0n, c; do { if (i >= b.length) throw 0; c = b[i++]; r |= BigInt(c & 127) << s; s += 7n; } while (c & 128); return r; };
	while (i < b.length) { const k = Number(v()), f = k >> 3, w = k & 7; if (!f) throw 0; let x;
		if (w === 0) { x = v(); x = x > 10n ** 12n ? '#' : Number(x); } else if (w === 1) { if (i + 8 > b.length) throw 0; x = b.readDoubleLE(i); i += 8; } else if (w === 5) { x = b.readFloatLE(i); i += 4; } else if (w === 2) { const n = Number(v()); if (i + n > b.length) throw 0; const t = b.subarray(i, i + n); i += n; try { x = n ? proto(t) : ''; } catch { x = t.toString(); } } else throw 0;
		(o[f] ??= []).push(x); }
	return o;
};
let synced = {};
const news = t => { const now = proto(Buffer.from(t, 'base64')), o = {}; const walk = (a, b, at) => { for (const k of new Set([...Object.keys(a || {}), ...Object.keys(b)])) { const x = JSON.stringify(a?.[k]), y = JSON.stringify(b[k]); if (x === y) continue; if (b[k]?.length === 1 && typeof b[k][0] === 'object') walk(a?.[k]?.[0], b[k][0], at + k + '.'); else o[at + k] = y ?? 'gone'; } }; walk(synced, now, ''); synced = now; return o; };
const tidy = t => { try { const j = JSON.parse(t); if (j.synced_preferences) { j.synced_preferences = news(j.synced_preferences); delete j.synced_preferences_base_hash; } t = sorted(j); } catch { } return t.replace(/\d{15,}/g, '#').replace(/"token":"\w+"/, '"token":"…"').slice(0, 4000); };
let sent = [];
const listen = p => {
	p.on('request', r => { const u = new URL(r.url()); if (/\/api\/v1\//.test(u.pathname) && !QUIET.test(u.pathname)) sent.push(`${r.method()} ${u.pathname.replace(/\d{15,}/g, '#')}${u.search} ${tidy(r.postData() || '')}`); });
	p.on('websocket', w => w.on('framesent', f => {
		let m; try { m = JSON.parse(String(f.payload)); } catch { return; }
		if (QUIET.test(JSON.stringify(m))) return;
		if (m.op === 'ws.text') { let g; try { g = JSON.parse(m.text); } catch { return; } if (g.op === 1 || g.op === 2) return; sent.push('live ' + sorted(g).replace(/\d{15,}/g, '#')); return; }
		delete m.id; delete m.conn; sent.push('relay ' + tidy(JSON.stringify(m)));
	}));
};
const wait = (p, ms = 450) => p.waitForTimeout(ms);
const settle = async p => { let n; do { n = sent.length; await wait(p, 350); } while (n !== sent.length); };
const flush = name => { console.log(name); for (const s of sent) console.log('    ' + s); sent = []; };
// All controls of the page, in order, with the state each shows.
const look = p => p.evaluate(() => {
	const d = [...document.querySelectorAll('[role=dialog]')].filter(e => e.offsetParent !== null || e.getClientRects().length).pop(); if (!d) return [];
	const said = e => (e.getAttribute('aria-label') || (e.getAttribute('aria-labelledby') || '').split(' ').map(i => document.getElementById(i)?.innerText || '').join(' ').trim() || e.closest('label')?.innerText || e.innerText || e.placeholder || '').replace(/\s+/g, ' ').slice(0, 60);
	return [...d.querySelectorAll('[role=switch],[role=radio],[role=combobox],[role=slider],[role=checkbox],input[type=checkbox],input[type=radio],input[type=range]')].map(e => {
		const role = e.getAttribute('role') || e.type;
		return {role, name: said(e), on: e.getAttribute('aria-checked') ?? (e.type === 'checkbox' || e.type === 'radio' ? String(e.checked) : null) ?? e.getAttribute('aria-valuenow') ?? (role === 'combobox' ? (e.value || e.innerText || e.parentElement?.innerText || '').replace(/\s+/g, ' ').slice(0, 60) : e.value ?? ''), off: e.disabled || e.getAttribute('aria-disabled') === 'true'};
	});
});
const text = p => p.evaluate(() => [...document.querySelectorAll('[role=dialog],[role=alertdialog],[role=alert],[role=status],[data-flx*=toast]')].map(e => e.innerText).join('\n').split('\n').map(s => s.trim()).filter(Boolean)).then(l => l.map(s => s.replace(/127\.0\.0\.1:\d+/g, '(here)')));
const ALL = '[role=switch],[role=radio],[role=combobox],[role=slider],[role=checkbox],input[type=checkbox],input[type=radio],input[type=range]';
const nth = (p, i) => p.locator('[role=dialog]:visible').last().locator(ALL).nth(i);
const changes = (a, b) => { const o = []; if (a.length !== b.length) o.push(`controls ${a.length} -> ${b.length}`); b.forEach((c, i) => { const x = a[i]; if (!x || x.name !== c.name || x.role !== c.role) { if (a.length === b.length) o.push(`${i} is now ${c.role} ${c.name}`); } else if (x.on !== c.on || x.off !== c.off) o.push(`${c.role} ${c.name}: ${x.on}${x.off ? ' off' : ''} -> ${c.on}${c.off ? ' off' : ''}`); }); return o; };
const words = (a, b) => { const A = new Set(a), B = new Set(b); return [...b.filter(x => !A.has(x)).map(x => '+ ' + x), ...a.filter(x => !B.has(x)).map(x => '- ' + x)].map(x => x.slice(0, 160)).filter(x => !/\d+ (ms|kbit|dB)|\d\d:\d\d/.test(x)); };
const back = async (p, tab) => { // a second dialog that opened is closed again
	for (let i = 0; i < 3; i++) {
		const n = await p.locator(DIALOG).count(); if (n < 2) break;
		await p.keyboard.press('Escape');
		for (let k = 0; k < 15 && await p.locator(DIALOG).count() >= n; k++) await wait(p, 100);
	}
	if (!await p.locator(MENU).first().isVisible().catch(() => false)) await go(p, tab);
};
// `relay_help` is a page of the person's settings, `guild:relay_hosts` one of the community's.
const go = async (p, tab) => {
	const guild = tab.startsWith('guild:'), id = guild ? '#guild-settings-tab-' + tab.slice(6) : '#settings-tab-' + tab;
	if (!await p.locator(id).isVisible().catch(() => false)) {
		if (guild) { await require('./screens.js').helpers.guildSettings(p, tab.slice(6)); await wait(p, 900); await settle(p); return; }
		await p.locator('[data-flx="app.user-area.user-area-inner.control-button.settings-click"]:visible').first().click(); await p.locator(MENU).first().waitFor();
	}
	await p.locator(id).click(); await wait(p, 900); await settle(p);
};
const step = async (p, name, act) => {
	const a = await look(p), t = await text(p); let fault = '';
	try { await act(); } catch (e) { fault = ' FAILED ' + e.message.split('\n')[0].slice(0, 120); }
	await settle(p); const b = await look(p), u = await text(p);
	flush('  ' + name + fault); for (const c of [...changes(a, b), ...words(t, u)]) console.log('      ' + c); return b;
};
module.exports = {MENU, DIALOG, ALL, listen, wait, settle, flush, look, text, nth, changes, words, back, go, step, forget: () => { sent = []; }};
