// Handing the community to someone else, and the second step of signing in with a password. Everything is done in Alex's
// window; Mira's then shows what the new owner sees. node drive-owner.js <port of Alex's window>
const crypto = require('crypto');
let Q; try { Q = require('qrcode'); } catch { } // npm install qrcode@1.5.4, in NODE_PATH; without it the picture is not looked at
const {open} = require('./rig/lib.js');
const {helpers: {guild, flx, right}} = require('./screens.js');
const {DIALOG, listen, wait, settle, flush, go, step, text, forget} = require('./drive.js');
const PASSWORD = 'Proof-Password-2026!';
const said = console.log;
// What is new each time: keys, codes and how long is left.
console.log = (...parts) => said(...parts.map(t => String(t).replace(/\b([A-Z2-7]{4} ){3,}[A-Z2-7]{1,4}\b/g, '(key)').replace(/\b[0-9A-F]{8}(-[0-9A-F]{8}){3}\b/g, '(code)').replace(/\b\d{15,}\b/g, '#').replace(/\b[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}\b/g, '(id)').replace(/"value":"\d{6}"/g, '"value":"(digits)"')));
const box = p => p.locator(DIALOG).last();
const press = (p, n) => box(p).getByRole('button', {name: n, exact: true}).first().click({timeout: 5000});
const totp = (key, turn = 0) => {
	const bits = [...key.replace(/ /g, '')].map(c => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c).toString(2).padStart(5, '0')).join('');
	const count = Buffer.alloc(8); count.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000) + turn));
	const h = crypto.createHmac('sha1', Buffer.from(bits.match(/.{8}/g).map(b => parseInt(b, 2)))).update(count).digest();
	return String((h.readUInt32BE(h[19] & 15) & 0x7fffffff) % 1e6).padStart(6, '0');
};
(async () => {
	const p = await open('Alex', +process.argv[2]); p.setDefaultTimeout(6000); listen(p);
	let uri = ''; p.on('websocket', w => w.on('framereceived', f => { const m = /otpauth:[^"\\]+/.exec(String(f.payload)); if (m) uri = m[0]; }));
	await p.reload(); await wait(p, 4000);
	const part = async (name, run) => { forget(); console.log('## ' + name); try { await run(); } catch (e) { console.log('FAILED ' + e.message.split('\n')[0].slice(0, 200)); } await settle(p); flush('  after'); };
	const all = async (w = p) => { for (const l of await text(w)) console.log('      | ' + l.slice(0, 200)); };
	const shape = (w, at) => w.locator(at).last().evaluate(e => { // the elements, their names and sizes
		const o = []; const go = (e, n) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); o.push(' '.repeat(n) + [e.tagName, e.className.baseVal ?? e.className, e.getAttribute('data-flx') || '', e.getAttribute('role') || '', e.getAttribute('aria-label') || '', Math.round(r.width) + 'x' + Math.round(r.height), s.color, s.backgroundColor, e.disabled ? 'off' : '', e.children.length ? '' : e.textContent].join(' ').replace(/\d{15,}/g, '#')); for (const c of e.children) go(c, n + 1); };
		go(e, 0); return o; }).then(l => l.forEach(x => console.log('      ' + x)));
	const crowns = async (w, name) => { console.log('      crown ' + name + ': ' + await w.evaluate(() => [...document.querySelectorAll('[data-flx*="member-list-item"]')].filter(e => e.querySelector('[class*=crownIcon]')).map(e => e.innerText.split('\n')[0]).filter((t, i, l) => t && l.indexOf(t) === i).join(','))); };
	const members = async w => { if (!await w.locator('[data-flx^="channel.member-list-item"]:visible').count()) await w.getByRole('button', {name: /show members|member list/i}).first().click().catch(() => { }); await wait(w, 800); };
	const menu = async (w, name) => { await right(w, w.locator('[data-flx^="channel.member-list-item"]:visible', {hasText: name}).first()); await wait(w, 700); console.log(`      menu of ${name}: ` + (await w.locator('[role=menu]:visible').allInnerTexts()).join(' ').replace(/\s*\n\s*/g, ' / ')); await w.keyboard.press('Escape'); await wait(w, 400); };
	const header = async w => { await flx(w, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(w, 700); console.log('      header: ' + (await w.locator('[role=menu]:visible').allInnerTexts()).join(' ').replace(/\s*\n\s*/g, ' / ')); await w.keyboard.press('Escape'); await wait(w, 400); };
	const section = '[data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.search"]';
	const input = p.locator(section + ' input[role=combobox]');
	const offered = async () => console.log('      offered: ' + (await p.locator('[role=option]:visible').allInnerTexts()).map(t => t.replace(/\s+/g, ' ')).join(' | '));
	await part('before', async () => { await guild(p); await members(p); await crowns(p, 'Alex'); await menu(p, 'Mira'); await menu(p, 'Alex'); await header(p); });
	await part('choosing', async () => {
		await go(p, 'guild:overview'); await all(); await shape(p, `section:has(${section})`);
		await step(p, 'open', async () => { await input.click(); await wait(p, 500); }); await offered(); await shape(p, '[role=listbox]:visible');
		for (const t of ['mi', 'zzz', 'JON', 'Alex', 'mira#']) { await step(p, 'type ' + t, async () => { await input.fill(t); await wait(p, 900); }); await offered(); }
		const {users} = require((process.env.RIG_DIR || './rig/run') + '/state.json');
		await step(p, 'an id', async () => { const id = await p.evaluate(() => 0).then(() => users[2]); await input.fill(String(id)); await wait(p, 900); }); await offered();
		await step(p, 'choose Mira', async () => { await input.fill('mir'); await wait(p, 900); await p.locator('[role=option]:visible').first().click(); await wait(p, 600); }); await shape(p, section);
		await step(p, 'clear', async () => { await p.locator(section + ' button[aria-label]:visible').first().click(); await wait(p, 500); }); await shape(p, section);
		await step(p, 'choose with keys', async () => { await input.fill('mira'); await wait(p, 900); await p.keyboard.press('Enter'); await wait(p, 600); });
	});
	await part('handing over', async () => {
		const button = p.locator('[data-flx="guild.transfer-ownership-modal.button.transfer"]');
		await step(p, 'open and cancel', async () => { await press(p, 'Transfer ownership'); await wait(p, 300); await press(p, 'Cancel'); await wait(p, 600); });
		const start = Date.now(); await step(p, 'open', async () => { await press(p, 'Transfer ownership'); await wait(p, 200); });
		await shape(p, '[role=dialog]:visible'); await p.locator('[data-flx="guild.transfer-ownership-modal.button.transfer"]:not([disabled])').waitFor({timeout: 12000});
		const took = (Date.now() - start) / 1000; console.log('      ready after ten seconds: ' + (took > 9 && took < 11.5) + ' ' + await button.innerText());
		await p.route('**/transfer-ownership', r => r.fulfill({status: 500, contentType: 'application/json', body: '{"code":"NO","message":"Not now"}'}));
		await step(p, 'refused', async () => { await button.click(); await wait(p, 1200); }); await p.unroute('**/transfer-ownership'); await p.keyboard.press('Escape'); await wait(p, 700); await all();
		await step(p, 'done', async () => { await button.click(); await wait(p, 200); });
		const toast = p.locator('[data-flx="ui.toast.toast.toast.click"]'); console.log('      ' + await toast.innerText()); const shown = Date.now(); await toast.waitFor({state: 'detached'});
		console.log('      soon gone: ' + (Date.now() - shown < 1800)); await all();
		for (let i = 0; i < 4 && await p.locator(DIALOG).count(); i++) { await p.keyboard.press('Escape'); await wait(p, 700); }
	});
	const m = await open('Mira', +process.argv[2] + 1); m.setDefaultTimeout(6000);
	await part('afterwards', async () => {
		await guild(p); await members(p); await crowns(p, 'Alex'); await menu(p, 'Mira'); await menu(p, 'Alex'); await menu(p, 'Jonas'); await header(p);
		await go(p, 'guild:overview'); console.log('      Alex still offered: ' + await p.locator(section).count()); await p.keyboard.press('Escape'); await wait(p, 800);
		await guild(m); await members(m); await crowns(m, 'Mira'); await menu(m, 'Alex'); await menu(m, 'Mira'); await header(m);
		await go(m, 'guild:overview'); await all(m); await go(m, 'guild:roles'); await all(m);
	});
	const field = n => box(p).getByLabel(n, {exact: true}).first();
	let key = '';
	await part('a second step', async () => {
		await go(p, 'account_security'); await all(); const password = () => field('Your password for this community');
		await step(p, 'no password', async () => { await press(p, 'Set up'); await wait(p, 700); });
		await step(p, 'wrong password', async () => { await password().fill('wrong'); await press(p, 'Set up'); await wait(p, 1500); });
		await step(p, 'set up', async () => { await password().fill(PASSWORD); await press(p, 'Set up'); await wait(p, 1500); });
		const canvas = p.locator('[data-flx="ui.qr-code-canvas.canvas"]'); await shape(p, 'section:has(canvas), [class*=section]:has(canvas)');
		const seen = await canvas.evaluate(c => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data, o = []; for (let i = 0; i < d.length; i += 4) o.push(d[i] === d[i + 1] && d[i] === d[i + 2] && d[i + 3] === 255 ? d[i] : -1); return o; });
		if (Q) { const code = Q.create(uri).modules, scale = 180 / code.size, wide = Math.sqrt(seen.length);
		console.log(`      picture ${wide}, wrong dots ` + seen.filter((v, i) => { const x = i % wide - 10, y = Math.floor(i / wide) - 10; const dark = x >= 0 && y >= 0 && x < 180 && y < 180 && code.data[Math.floor(y / scale) * code.size + Math.floor(x / scale)]; return v !== (dark ? 0 : 255); }).length); }
		key = new URL(uri).searchParams.get('secret');
		await step(p, 'copy the key', async () => { await press(p, 'Copy'); await wait(p, 300); }); console.log('      copied the key: ' + (await p.evaluate(() => navigator.clipboard.readText()) === key));
		await step(p, 'cancel', async () => { await press(p, 'Cancel'); await wait(p, 700); });
		await step(p, 'set up again', async () => { await password().fill(PASSWORD); await press(p, 'Set up'); await wait(p, 1500); }); key = new URL(uri).searchParams.get('secret');
		await step(p, 'no code', async () => { await press(p, 'Turn on'); await wait(p, 900); });
		await step(p, 'wrong code', async () => { await field('Code from the app').fill('abc'); await press(p, 'Turn on'); await wait(p, 1500); });
		await step(p, 'turn on', async () => { await field('Code from the app').fill(totp(key)); await press(p, 'Turn on'); await wait(p, 2000); }); await all();
		const codes = p.locator('[class*=mono]:visible').last(); console.log('      lines ' + await codes.evaluate(e => [e.innerText.split('\n').length, getComputedStyle(e).whiteSpace, Math.round(e.getBoundingClientRect().height)].join(' ')));
		await step(p, 'copy the codes', async () => { await press(p, 'Copy'); await wait(p, 300); });
		const list = (await p.evaluate(() => navigator.clipboard.readText())).split('\n'); console.log('      copied ' + list.length);
		await step(p, 'saved', async () => { await press(p, 'I have saved them'); await wait(p, 800); }); await all();
		const both = async (code, name) => { await password().fill(PASSWORD); await field('Code from the app, or a recovery code').fill(code); await press(p, name); await wait(p, 2000); };
		await step(p, 'new codes', () => both(list[0], 'Make new recovery codes')); await step(p, 'saved', async () => { await press(p, 'I have saved them'); await wait(p, 800); });
		await step(p, 'off with an old code', () => both(list[1], 'Turn off')); await all();
		await step(p, 'off', () => both(totp(key, 1), 'Turn off')); await all();
		await p.reload(); await wait(p, 4000); await go(p, 'account_security'); await all();
	});
	await m.close_(); await p.close_(); process.exit(0);
})().catch(e => { console.log('STOPPED', e.stack); process.exit(1); });
