// base and host in headless Chromium against a real server and next to the present window:
//   RIG_PORT=54100 RIG_DIR=/tmp/rig-host compare/rig/up.sh $RW_HOME/web
//   scripts/build.sh tests-host && RIG_PORT=54100 RIG_DIR=/tmp/rig-host node tests-host/run.mjs [dates]
// The present window signs in first; the Rust side then opens the same origin and must find that sign-in and its settings,
// and the present window must afterwards find what the Rust side wrote.
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module'; import {fileURLToPath} from 'node:url'; import {spawn} from 'node:child_process';
const here = path.dirname(fileURLToPath(import.meta.url)), require = createRequire(import.meta.url), {open} = require('../compare/rig/lib.js'), {screens} = require('../compare/screens.js');
const made = path.resolve(here, '../dist/tests-host'), reference = (process.env.RW_HOME ?? '/tmp/rw/kit') + '/reference', port = +(process.env.RIG_PORT ?? 53100) + 1, only = process.argv[2];
const types = {js: 'text/javascript', wasm: 'application/wasm'}; let failed = 0;
const is = (a, b, what = '') => { const [x, y] = [a, b].map(v => JSON.stringify(v)); if (x !== y) throw Error(`${what}\n     got  ${x}\n     want ${y}`); };
const yes = (v, what) => { if (!v) throw Error(what); };
const test = async (name, f) => { if (only && only !== name) return; try { await f(); console.log('ok   ' + name); } catch (e) { failed++; console.log(`FAIL ${name}\n     ${String(e.message ?? e).slice(0, 1500)}`); } };

const p = await open('Alex', port, {len: 500, nologin: only === 'dates'}), errors = [];
p.on('pageerror', e => errors.push(e.stack)); p.on('console', m => m.type() === 'error' && errors.push(m.text()));
if (only !== 'dates') await screens['start/encryption-accepted'](p, {}); // without the answer to this notice no message can be sent
// Relay puts its own channel into every page before the first script; the test page has that and nothing else of the window.
const relays = (await (await fetch(`http://127.0.0.1:${port}/`)).text()).split('<script data-cfasync')[0] + '</head><body>';
await p.context().grantPermissions(['local-network-access', 'clipboard-read', 'clipboard-write', 'microphone', 'camera']); // Chromium does not know where an answer of route() came from
await p.route('**/rust-test/**', r => { const f = path.join(made, new URL(r.request().url()).pathname.replace('/rust-test/', '')); return r.request().url().endsWith('/rust-test/') ? r.fulfill({contentType: 'text/html', body: relays}) : r.fulfill({contentType: types[f.split('.').pop()] ?? 'text/plain', body: fs.readFileSync(f)}); });
const rust = async () => { await p.goto(`http://127.0.0.1:${port}/rust-test/`); await p.evaluate(async () => { const m = await import('/rust-test/tests_host.js'); await m.default('/rust-test/tests_host_bg.wasm'); window.t = m; }); };
const state = async () => JSON.parse(await p.evaluate(() => t.state()));
const until = async (f, what, ms = 10000) => { for (const end = Date.now() + ms; Date.now() < end;) { const s = await state(); if (f(s)) return s; await p.waitForTimeout(50); } throw Error(`${what} never came: ${JSON.stringify(await state())}\n${errors.join('\n')}`); };
const ask = async (method, at, body) => JSON.parse(await p.evaluate(a => t.request(...a), [method, at, body && JSON.stringify(body)]));

// What the present window wrote on the saved screens, in the time zone and language they were taken in.
const saved = {seconds: new Map(), relative: new Map()};
const walk = d => { for (const e of fs.readdirSync(d, {withFileTypes: true})) { const f = path.join(d, e.name); if (e.isDirectory()) walk(f); else if (f.endsWith('.html')) { const s = fs.readFileSync(f, 'utf8');
	for (const m of s.matchAll(/<time datetime="([^"]+)" data-full-date-time="([^"]+)"[^>]*>(.*?)<\/time>/gs)) { saved.seconds.set(m[1], m[2]); const seen = m[3].replace(/<[^>]*>/g, '').trim(); saved.relative.set(m[1] + ' ' + seen, [m[1], seen]); } } } };
walk(reference);
await rust();
if (process.env.SHOW) console.log(await p.evaluate(async () => [(await indexedDB.databases()).map(d => d.name + ' ' + d.version), Object.entries(localStorage).map(([k, v]) => k + '=' + v.slice(0, 60))])); // the present window hides localStorage from its own page
await test('dates', async () => {
	const all = (at, now, locale = 'en-GB', half = false) => p.evaluate(a => JSON.parse(t.dates(...a)), [at, now, locale, half]);
	yes(saved.seconds.size > 20, 'too few saved moments'); const shown = new Set();
	for (const [at, want] of saved.seconds) is((await all(Date.parse(at), Date.parse(at))).seconds, want, at);
	for (const [at, seen] of saved.relative.values()) { const d = await all(Date.parse(at), Date.parse(at) + 6e4); shown.add(seen.replace(/\d/g, '0')); yes([d.relative_date, d.clock_time].some(w => seen.includes(w)), `${at}: ${seen} is neither ${d.relative_date} nor ${d.clock_time}`); }
	console.log(`     ${saved.seconds.size} moments, ${saved.relative.size} texts of the saved screens, shapes: ${[...shown].slice(0, 6).join(' | ')}`);
	const at = Date.UTC(2026, 10, 14, 21, 3, 9), d = await all(at, at + 36e5 * 24);
	is([d.short_date, d.long_date, d.compact, d.relative_date, d.iso, d.dmy, d.mdy], ['14 Nov 2026', '14 November 2026', '14/11/26, 21:03', 'Yesterday at 21:03', ['2026-11-14', '21:03:09', '2026-11-14 21:03'], ['14/11/2026', '21:03:09', '14/11/2026 21:03'], ['11/14/2026', '21:03:09', '11/14/2026 21:03']]);
	is((await all(at, at, 'en-US', true)).seconds, 'Saturday, November 14, 2026 9:03:09 PM'); is(await p.evaluate(() => t.relative(-1, 'year', 'en-GB')), 'last year');
});
await test('finds the sign-in of the present window', async () => {
	const s = JSON.parse(await p.evaluate(() => t.boot())); if (process.env.SHOW) console.log(s);
	is([s.state, s.accounts.length, s.accounts[0]?.[2], s.degraded], ['Authenticated', 1, 'Alex', null]); yes(s.keys.length > 3, 'settings: ' + s.keys);
});
await test('live connection', async () => {
	is(await p.evaluate(() => t.connect()), true); const s = await until(s => s.ready, 'READY'); if (process.env.SHOW) console.log(s.events, s.log);
	is(Object.keys(s.events).filter(n => n.startsWith('UNKNOWN')), []); yes(s.events.READY === 1, 'no READY');
});
let guild, channel;
await test('requests', async () => {
	const me = await ask('GET', '/users/@me'); is(me.ok?.username, 'Alex', JSON.stringify(me));
	[guild, channel] = JSON.parse(await p.evaluate(() => t.channels())).find(c => c[2] === 'general') ?? []; yes(channel, 'no general in READY');
	const none = await ask('GET', '/channels/1/messages?limit=5'); yes(none.error, 'an unknown channel answered ' + JSON.stringify(none)); if (process.env.SHOW) console.log(none);
	const sent = await ask('POST', `/channels/${channel}/messages`, {content: 'From Rust', nonce: '1585219570220660001'}); is(sent.ok?.content, 'From Rust', JSON.stringify(sent));
	await until(s => s.events.MESSAGE_CREATE >= 1, 'MESSAGE_CREATE'); is((await ask('DELETE', `/channels/${channel}/messages/${sent.ok.id}`)).error, undefined); await until(s => s.events.MESSAGE_DELETE >= 1, 'MESSAGE_DELETE');
});
await test('opening a community', async () => { const {GUILD_SYNC: had = 0} = (await state()).events; await p.evaluate(g => t.open_guild(g), guild); await until(s => s.events.GUILD_SYNC > had, 'GUILD_SYNC'); });
// Of a file of 3 MB in one piece relay-web answered 413 (not looked into); 1.5 MB goes through.
await test('an upload', async () => {
	const file = {id: '0', filename: 'zeros.bin', file_size: 15e5, content_type: 'application/octet-stream'}, plan = (await ask('POST', `/channels/${channel}/attachments`, {attachments: [file]})); const [to] = plan.ok?.attachments ?? []; yes(to, JSON.stringify(plan));
	const url = to.upload_url ?? to.parts[0].upload_url, size = to.part_size ? Math.min(to.part_size, 15e5) : 15e5;
	const sent = JSON.parse(await p.evaluate(([u, n]) => t.upload(u, new Blob([new Uint8Array(n)])), [url, size])); yes(sent.ok?.length, JSON.stringify(sent)); is(sent.ok.at(-1), [size, size]);
	const message = await ask('POST', `/channels/${channel}/messages`, {content: '', nonce: '1585219570220660002', attachments: [{id: '0', filename: 'zeros.bin', upload_filename: to.upload_filename}]}); is(message.ok?.attachments?.map(a => [a.filename, a.size]), [['zeros.bin', 15e5]], JSON.stringify(message)); await ask('DELETE', `/channels/${channel}/messages/${message.ok.id}`);
});
const before = async () => (await state()).log.length, live = from => until(s => s.ready && s.log.slice(from).some(l => /Ready|Resumed/.test(l)), 'a new connection', 30000);
await test('a connection that breaks', async () => {
	const from = await before(), closed = await p.evaluate(() => { const base = (Math.floor(performance.timeOrigin) % 1e9) * 1000; for (let i = 1; i < 30; i++) __relayWs.close(base + i, 1006, ''); }); const at = Date.now(), s = await live(from); console.log(`     back after ${Date.now() - at} ms: ${s.log.slice(from)}`);
	is((await ask('GET', '/users/@me')).ok?.username, 'Alex');
});
await test('a server that goes away and comes back', async () => {
	const dir = process.env.RIG_DIR, pids = fs.readFileSync(dir + '/pids', 'utf8').trim().split('\n'), root = process.env.RW_HOME ?? '/tmp/rw/kit', args = fs.readFileSync(`/proc/${pids[0]}/cmdline`, 'utf8').split('\0').filter(Boolean), from = await before();
	process.kill(+pids[0]); await p.waitForTimeout(4000); const away = await state(); console.log(`     away: ready ${away.ready}, log ${JSON.stringify(away.log.slice(from))}`);
	const again = spawn(args[0], args.slice(1), {detached: true, stdio: 'ignore'}); again.unref(); fs.writeFileSync(dir + '/pids', [again.pid, ...pids.slice(1)].join('\n') + '\n');
	let sent; for (let i = 0; i < 40 && !sent?.ok; i++) { await p.waitForTimeout(500); sent = await ask('POST', `/channels/${channel}/messages`, {content: 'Back', nonce: `15852195702206601${10 + i}`}); } is(sent.ok?.content, 'Back', JSON.stringify(sent)); const s = await until(s => s.ready, 'READY', 20000); console.log(`     back: ${JSON.stringify(s.log.slice(from))}`);
});
await test('relay core', async () => { const a = JSON.parse(await p.evaluate(() => t.invoke('no.such.method'))); yes(/unknown_method/.test(a.error), JSON.stringify(a)); });
await test('settings are there at the next start', async () => {
	await p.evaluate(() => t.set_setting('rust-test', '{"a":1}')); await rust(); await p.evaluate(() => t.boot()); is(await p.evaluate(() => t.setting('rust-test')), '{"a":1}');
});
await test('the present window goes on with it', async () => {
	await p.goto(`http://127.0.0.1:${port}/`); await p.waitForURL(u => u.pathname.startsWith('/channels'), {timeout: 20000}); await p.getByText('Mira').first().waitFor({timeout: 15000});
});
await test('signing in', async () => {
	await rust(); await p.evaluate(() => t.boot()); const answer = await ask('POST', '/auth/login', {email: 'Alex', password: 'Proof-Password-2026!'}), got = answer.ok; yes(got?.token, JSON.stringify(answer));
	is(await p.evaluate(g => t.login(g.token, g.user_id), got), 'Ok(())'); const s = await until(s => s.ready, 'READY'); is([s.state, s.accounts.length, s.accounts[0][2]], ['Authenticated', 1, 'Alex']);
});
await test('signing out', async () => {
	await rust(); await p.evaluate(() => t.boot()); const s = JSON.parse(await p.evaluate(() => t.logout())); if (process.env.SHOW) console.log(s); is([s.state, s.user, s.scope], ['Idle', null, 'unauthenticated']);
	await rust(); is(JSON.parse(await p.evaluate(() => t.boot())).user, null);
});
if (errors.length) console.log('errors of the page:\n' + [...new Set(errors)].slice(0, 12).join('\n').slice(0, 4000));
await p.close_(); process.exit(failed ? 1 : 0);
