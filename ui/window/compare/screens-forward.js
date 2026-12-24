// Forwarding a message: scripts/compare-live.sh forward/ draws these in the present window and in the Rust one and compares
// what both send. They follow each other: what one forwards is on the next one's screen.
const fs = require('fs');
const {helpers: h} = require('./screens.js');
const {channel, flx, wait, right, pick, message, type, openDm,} = h;
const S = {}; exports.screens = S;
const box = p => p.locator('[role=dialog]:visible').last();
const row = (p, n) => flx(p, 'messaging.forward-modal.button').filter({hasText: n}).first();
const search = p => flx(p, 'messaging.forward-modal.input.set-search-query.text');
const choose = async (p, n) => { await search(p).fill(n); await wait(p, 500); await row(p, n).click(); await wait(p, 200); };
const send = async (p, ms = 2500) => { await box(p).getByRole('button', {name: /^Send/}).click(); await wait(p, ms); };
const comment = async (p, t) => { await box(p).locator('[contenteditable=true]').last().click(); await p.keyboard.type(t, {delay: 15}); await wait(p, 400); };
const ask = async (p, t) => { await right(p, message(p, t)); await pick(p, 'Forward', 900); };
const viewer = async p => { await channel(p, 'general'); await p.getByRole('button', {name: 'Open image in full view'}).first().click(); await wait(p, 900); };

// What is written and sent, with new ids counted and the keys in one order (neither says anything to Relay).
const sorted = t => { try { return JSON.stringify(JSON.parse(t), (k, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : 1)) : v); } catch { return t; } };
const listen = p => p.on('request', r => {
	if (!process.env.REQ_LOG || r.method() === 'GET' || !/\/(messages|channels)\b/.test(r.url()) || /ack|typing/.test(r.url())) return;
	const seen = {}; const said = `${r.method()} ${new URL(r.url()).pathname} ${sorted(r.postData() || '')}`;
	fs.appendFileSync(process.env.REQ_LOG, said.replace(/\d{15,}/g, n => '#' + (seen[n] ??= Object.keys(seen).length + 1)) + '\n');
});

S['forward/accepted'] = async (p, x) => { listen(p); await require('./screens.js').screens['start/encryption-accepted'](p, x); };
S['forward/bar'] = async p => { await channel(p, 'general'); const m = message(p, 'Notes and code'); await m.scrollIntoViewIfNeeded(); await m.hover(); await wait(p); };
S['forward/bar-tooltip'] = async p => { await S['forward/bar'](p); await p.getByRole('button', {name: 'Forward', exact: true}).last().hover(); await wait(p, 900); };
S['forward/menu'] = async p => { await channel(p, 'general'); await right(p, message(p, 'Notes and code')); };
S['forward/poll-menu'] = async p => { await channel(p, 'general'); await right(p, message(p, 'When do we play?')); };
S['forward/open'] = async p => { await channel(p, 'general'); await ask(p, 'Notes and code'); };
S['forward/open-from-bar'] = async p => { await S['forward/bar'](p); await p.getByRole('button', {name: 'Forward', exact: true}).last().click(); await wait(p, 900); };
S['forward/searched'] = async p => { await S['forward/open'](p); await search(p).fill('wor'); await wait(p, 600); };
S['forward/nothing-found'] = async p => { await S['forward/open'](p); await search(p).fill('zzzz'); await wait(p, 600); };
S['forward/several-chosen'] = async p => { await S['forward/open'](p); await choose(p, 'planning'); await choose(p, 'workshop'); await choose(p, 'Mira'); await wait(p, 600); };
S['forward/commented'] = async p => { await S['forward/several-chosen'](p); await comment(p, 'Have a **look**'); };
S['forward/sent-to-three'] = async p => { await S['forward/commented'](p); await send(p, 5000); };
S['forward/arrived-planning'] = p => channel(p, 'planning');
S['forward/arrived-workshop'] = p => channel(p, 'workshop');
S['forward/arrived-mira'] = p => openDm(p, 'Mira');
S['forward/of-a-forward'] = async p => { await channel(p, 'planning'); const m = p.locator('[data-message-id]:visible').filter({hasText: 'Notes and code'}).last(); await right(p, m); };
S['forward/of-a-forward-open'] = async p => { await S['forward/of-a-forward'](p); await pick(p, 'Forward', 900); };
S['forward/one-goes-there'] = async p => { await S['forward/of-a-forward-open'](p); await choose(p, 'staff-only'); await send(p, 4000); };
S['forward/viewer'] = viewer;
S['forward/picture-open'] = async p => { await viewer(p); await p.getByRole('button', {name: 'Forward media'}).first().click(); await wait(p, 900); };
S['forward/picture-sent'] = async p => { await S['forward/picture-open'](p); await choose(p, 'planning'); await send(p, 4000); };
S['forward/shift-stays'] = async p => { await S['forward/open'](p); await choose(p, 'planning'); await p.keyboard.down('Shift'); await send(p, 2500); await p.keyboard.up('Shift'); };
S['forward/from-a-conversation'] = async p => { await openDm(p, 'Mira'); await ask(p, 'Great!'); await choose(p, 'planning'); await wait(p, 600); };
S['forward/from-a-conversation-sent'] = async p => { await S['forward/from-a-conversation'](p); await send(p, 4000); };
S['forward/most-chosen'] = async p => { await S['forward/open'](p); for (const n of ['general', 'planning', 'workshop', 'staff-only', 'news', 'Mira']) { await search(p).fill(n); await wait(p, 500); const r = row(p, n); if (await r.count() && await r.isEnabled()) await r.click(); await wait(p, 200); } await wait(p, 600); };
S['forward/refused'] = async p => { await p.route(/\/channels\/\d+\/messages$/, r => r.request().method() === 'POST' ? r.fulfill({status: 400, json: {code: 'RELAY_FORWARD_FAILED', message: "There is nothing in this message to forward."}}) : r.continue()); await S['forward/open'](p); await choose(p, 'planning'); await send(p); };
S['forward/refused-closed'] = async p => { await p.unrouteAll(); await channel(p, 'planning'); };

// An encrypted message in a community that stops being encrypted: `protect` acts as the administrator, on the server.
const protect = async level => { const at = JSON.parse(fs.readFileSync(process.env.RIG_DIR + '/state.json')); const call = (method, path, body) => fetch(at.base + path, {method, headers: {'Content-Type': 'application/json', Authorization: 'Bearer ' + at.tokens[0]}, body: body && JSON.stringify(body)}); const now = (await (await call('GET', '/api/bootstrap')).json()).protection; const r = await call('PUT', '/api/protection', {level, expected_revision: now.revision}); if (!r.ok) throw new Error('protection ' + r.status + ' ' + await r.text()); };
S['forward/encrypted-written'] = async p => { await protect('protected'); await wait(p, 4000); await channel(p, 'planning'); await type(p, 'Only for us'); await p.keyboard.press('Enter'); await wait(p, 6000); };
S['forward/encrypted-nowhere-chosen'] = async (p, x) => { await protect('open'); await wait(p, 4000); await require('./screens.js').screens['start/encryption-accepted'](p, x); await channel(p, 'planning'); await ask(p, 'Only for us'); };
S['forward/encrypted-warned'] = async p => { await channel(p, 'planning'); await ask(p, 'Only for us'); await choose(p, 'workshop'); await wait(p, 900); };
S['forward/encrypted-warned-person'] = async p => { await channel(p, 'planning'); await ask(p, 'Only for us'); await choose(p, 'Mira'); await wait(p, 1500); };
S['forward/encrypted-sent'] = async p => { await S['forward/encrypted-warned'](p); await send(p, 4000); };
