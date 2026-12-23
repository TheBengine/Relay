// The whole of `state` in headless Chromium against a real server and next to the present window:
//   RIG_PORT=55100 RIG_DIR=/tmp/rig-state compare/rig/up.sh $RW_HOME/web
//   scripts/build.sh tests-state && RIG_PORT=55100 node tests-state/run.mjs
// Every run needs a fresh community: signing out makes Relay forget that sending unprotected was accepted.
// The present window signs in first and then serves as the other side: what it does must arrive in the stores.
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module'; import {fileURLToPath} from 'node:url';
const here = path.dirname(fileURLToPath(import.meta.url)), require = createRequire(import.meta.url), {open} = require('../compare/rig/lib.js'), {screens} = require('../compare/screens.js');
const made = path.resolve(here, '../dist/tests-state'), port = +(process.env.RIG_PORT ?? 53100) + 1, types = {js: 'text/javascript', wasm: 'application/wasm'}; let failed = 0;
const is = (a, b, what = '') => { const [x, y] = [a, b].map(v => JSON.stringify(v)); if (x !== y) throw Error(`${what}\n     got  ${x}\n     want ${y}`); };
const yes = (v, what) => { if (!v) throw Error(what); };
const test = async (name, f) => { try { await f(); console.log('ok   ' + name); } catch (e) { failed++; console.log(`FAIL ${name}\n     ${String(e.message ?? e).slice(0, 2500)}`); } };

const p = await open('Alex', port, {len: 500}), errors = [];
p.on('pageerror', e => errors.push(e.stack)); p.on('console', m => m.type() === 'error' && errors.push(m.text()));
await screens['start/encryption-accepted'](p, {}); // without the answer to this notice no message can be sent
// Relay puts its own channel into every page before the first script; the test page has that and nothing else of the window.
const relays = (await (await fetch(`http://127.0.0.1:${port}/`)).text()).split('<script data-cfasync')[0] + '</head><body>';
await p.context().grantPermissions(['local-network-access', 'clipboard-read', 'clipboard-write', 'microphone', 'camera']);
await p.route('**/rust-test/**', r => { const at = new URL(r.request().url()).pathname, f = path.join(made, at.replace('/rust-test/', '')); return at === '/rust-test/' ? r.fulfill({contentType: 'text/html', body: relays}) : r.fulfill({contentType: types[f.split('.').pop()] ?? 'text/plain', body: fs.readFileSync(f)}); });
const state = async () => JSON.parse(await p.evaluate(() => t.state()));
const until = async (f, what, ms = 10000) => { for (const end = Date.now() + ms; Date.now() < end;) { const s = await state(); if (f(s)) return s; await p.waitForTimeout(50); } throw Error(`${what} never came: ${JSON.stringify(await state()).slice(-1200)}\n${errors.join('\n')}`); };
const load = async () => { await p.goto(`http://127.0.0.1:${port}/rust-test/`); return p.evaluate(async () => { const m = await import('/rust-test/tests_state.js'); await m.default('/rust-test/tests_state_bg.wasm'); window.t = m; return (await m.start()) ?? null; }); };

let guild, general;
await test('starts', async () => {
	is(await load(), null); const s = await until(s => s.initialization === 'Ready', 'READY');
	is([s.ready, s.me, s.hydrated, s.guilds.map(g => g.name), s.status], [true, 'Alex', true, ['The Commons'], s.status_setting]); // invisible after a run before: Relay keeps what is said on signing out;
	[guild] = s.guilds; general = guild.channels.find(c => c[1] === 'general');
	yes(general?.[2], 'general cannot be written to: ' + JSON.stringify(guild)); is(guild.members.length, 5); yes(s.private > 0, 'no direct messages'); is(s.news.Ready, 1);
});
await test('a community that is opened comes whole', async () => {
	await p.evaluate(at => t.go(at), `/channels/${guild.id}/${general[0]}`); const s = await until(s => s.news.GuildCreated >= 1 && s.selected[1], 'GUILD_SYNC and the selected channel');
	is(s.selected, [guild.id, general[0]]); is(s.guilds[0].channels.length, guild.channels.length);
});
const channel = async (id = general[0]) => JSON.parse(await p.evaluate(id => t.channel(id), id));
const untilChannel = async (f, what) => { for (const end = Date.now() + 10000; Date.now() < end; await p.waitForTimeout(50)) { const c = await channel(); if (f(c)) return c; } throw Error(`${what} never came: ${JSON.stringify(await channel()).slice(-1500)}\n${errors.join('\n')}`); };
const ask = async (method, at, body = {}) => is(await p.evaluate(a => t.request(...a), [method, at, JSON.stringify(body)]) ?? null, null, `${method} ${at}`);
let sent;
await test('the text field: shown at once, sent, changed, deleted', async () => {
	is(await p.evaluate(id => t.load(id), general[0]), true); const say = 'Typed in Rust', first = await p.evaluate(a => t.send(...a), [general[0], say]); is(first, `SENDING ${say}`);
	const mine = c => c.messages.filter(m => m[2].startsWith(say)), c = await untilChannel(c => mine(c).length === 1 && c.last === mine(c)[0][0], 'its own message'), [id] = mine(c)[0]; is(c.unread, false);
	is(await p.evaluate(a => t.edit(...a), [general[0], id, say + '!']), true); await untilChannel(c => mine(c)[0]?.[2] === say + '!', 'the change');
	is(await p.evaluate(a => t.remove(...a), [general[0], id]), true); await untilChannel(c => !mine(c).length, 'the deletion');
});
await test('messages: sent, changed, reacted to, deleted', async () => {
	is(await p.evaluate(id => t.load(id), general[0]), true); const had = (await channel()).messages.length; yes(had > 10, 'messages: ' + had);
	await ask('POST', `/channels/${general[0]}/messages`, {content: 'From the stores', nonce: '1585219570220660001'});
	const newest = c => c.messages.find(m => m[2] === 'From the stores'); sent = newest(await untilChannel(newest, 'the sent message')); is(sent[1], 'Alex');
	is((await channel()).last, sent[0]); await ask('PATCH', `/channels/${general[0]}/messages/${sent[0]}`, {content: 'Changed'}); await untilChannel(c => c.messages.some(m => m[0] === sent[0] && m[2] === 'Changed'), 'the change');
	await ask('PUT', `/channels/${general[0]}/messages/${sent[0]}/reactions/${encodeURIComponent('👍')}/@me`); await untilChannel(c => JSON.stringify(c.messages.find(m => m[0] === sent[0])?.[3]) === '[["👍",1,true]]', 'the reaction');
	await ask('DELETE', `/channels/${general[0]}/messages/${sent[0]}`); await untilChannel(c => !c.messages.some(m => m[0] === sent[0]), 'the deletion');
});
await test('what somebody else does arrives', async () => {
	const m = await open('Mira', port + 1, {len: 500}); await screens['start/encryption-accepted'](m, {}).catch(() => {});
	await m.getByText('general', {exact: true}).first().click(); const box = m.locator('[contenteditable=true]').last(); await box.waitFor({timeout: 15000}); await box.click(); await m.keyboard.type('Hello from Mira');
	await until(s => s.news.TypingStarted >= 1, 'TYPING_START'); await m.keyboard.press('Enter'); const c = await untilChannel(c => c.messages.some(m => m[2] === 'Hello from Mira'), 'her message');
	is(c.messages.find(m => m[2] === 'Hello from Mira')[1], 'Mira');
	const other = guild.channels.find(c => c[1] === 'planning')[0], marks = async f => { for (const end = Date.now() + 10000; Date.now() < end; await p.waitForTimeout(50)) if (f(await channel(other))) return; throw Error('marks: ' + JSON.stringify(await channel(other)).slice(-300)); };
	await p.evaluate(id => t.ack(id), other); await marks(c => !c.unread); await m.getByText('planning', {exact: true}).first().click(); await m.waitForTimeout(500); const there = m.locator('[contenteditable=true]').last(); await there.click(); await m.keyboard.type('Something new'); await m.keyboard.press('Enter');
	await marks(c => c.unread); await p.evaluate(id => t.ack(id), other); await marks(c => !c.unread); await m.close_();
});
await test("signs out", async () => { await p.evaluate(() => t.logout()); const s = await state(); is([s.initialization, s.ready, s.me, s.news.Ready], ["Loading", false, null, 1]); is(await load(), null); is((await state()).initialization, "Loading"); });
if (errors.length) console.log('errors of the page:\n' + [...new Set(errors)].slice(0, 12).join('\n').slice(0, 4000));
await p.close_(); process.exit(failed ? 1 : 0);
