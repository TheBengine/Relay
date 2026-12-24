// The settings when Relay's core refuses, is slow or says nothing, and when the server goes away while a page is open.
// node drive-trouble.js <port> refuse|slow|gone, with the rig's folder in RIG_DIR for `gone`.
const fs = require('fs'), {spawn} = require('child_process');
const {open} = require('./rig/lib.js');
const {listen, wait, settle, flush, look, text, back, go, step, forget} = require('./drive.js');
const mode = process.argv[3], port = +process.argv[2];
const TABS = ['relay_encryption', 'relay_connections', 'relay_storage', 'relay_updates', 'relay_help', 'privacy_safety', 'voice_video', 'notifications', 'account_security', 'advanced_settings'];
const show = async p => { for (const l of new Set(await text(p))) if (!/ago$|^[+-]?\d+ (ms|dB)/.test(l)) console.log('      ' + l.slice(0, 160)); };
const inDialog = p => p.locator('[role=dialog]:visible').last();
const flip = (p, n) => inDialog(p).getByRole('switch', {name: n}).first().click({timeout: 4000, force: true});
const press = (p, n) => inDialog(p).getByRole('button', {name: n}).first().click({timeout: 4000});
// Things to do on a page whose answers fail.
const acts = {
	relay_connections: [['tailscale', p => inDialog(p).getByRole('radio', {name: /^Tailscale/}).click({timeout: 4000})]],
	relay_updates: [['check', p => press(p, /Check for updates/)], ['early', p => flip(p, /Get new versions early/)]],
	relay_encryption: [['refresh', p => press(p, /Refresh devices/)]],
	relay_help: [['invite', p => press(p, /Invite friends/)]],
	privacy_safety: [['login', p => flip(p, /Remember my login/)]],
	appearance: [['favourites', p => inDialog(p).getByRole('switch').first().click({timeout: 4000, force: true})]],
	notifications: [['mention', p => inDialog(p).getByRole('radio', {name: /^Prefer @mention/}).click({timeout: 4000})], ['sounds', p => flip(p, /Enable Sounds/)]],
	voice_video: [['ptt', p => inDialog(p).getByRole('radio', {name: /Push to Talk/i}).click({timeout: 4000})]],
	account_security: [], relay_storage: [], advanced_settings: [['developer', p => flip(p, /Start calls|Confirm/)]],
};
(async () => {
	const p = await open('Alex', port); listen(p);
	let on = false;
	if (mode !== 'gone') {
		await p.routeWebSocket(/__relay\/host/, ws => {
			const core = ws.connectToServer(), slow = new Set();
			ws.onMessage(t => {
				let m = {}; try { m = JSON.parse(t); } catch { }
				if (on && m.op === 'relay.invoke') {
					if (mode === 'refuse') return ws.send(refusal(m.id));
					slow.add(m.id);
				}
				core.send(t);
			});
			core.onMessage(t => {
				const id = [...slow].find(i => new RegExp(`"id":\\s*${i}[,}]`).test(String(t)) && /"kind":\s*"result"/.test(String(t)));
				if (id !== undefined) { slow.delete(id); setTimeout(() => ws.send(t), 2500); } else ws.send(t);
			});
		});
		await p.route('**/api/v1/**', async r => {
			if (!on || r.request().method() === 'GET') return r.continue();
			if (mode === 'refuse') return r.fulfill({status: 403, json: {code: 'MISSING_PERMISSIONS', message: 'You are not allowed to do this.'}});
			await new Promise(f => setTimeout(f, 2500)); return r.continue();
		});
	}
	await p.reload(); await wait(p, 4000);
	if (mode === 'gone') return gone(p);
	await go(p, 'language'); on = true;
	for (const tab of TABS) {
		forget(); await p.locator('#settings-tab-' + tab).click(); await wait(p, 700);
		console.log('## ' + tab); await show(p);
		if (mode === 'slow') { await wait(p, 5600); await settle(p); console.log('  later'); await show(p); }
		await settle(p); flush('  asked');
		for (const [name, act] of acts[tab] || []) {
			await step(p, name, () => act(p));
			if (mode === 'slow') { const a = await look(p); await wait(p, 3000); console.log('    later'); (await look(p)).forEach((c, i) => { if (a[i]?.on !== c.on) console.log(`      ${c.name}: ${a[i]?.on} -> ${c.on}`); }); }
			await p.waitForTimeout(300); await back(p, tab);
		}
	}
	await p.close_(); process.exit(0);
})().catch(e => { console.log('STOPPED', e.stack); process.exit(1); });
const refusal = id => JSON.stringify({kind: 'deliver', value: {kind: 'result', id, ok: false, error: {code: 'failed', message: 'Relay could not do this today.'}}});
const gone = async p => {
	const dir = process.env.RIG_DIR, pid = +fs.readFileSync(dir + '/pids', 'utf8').split('\n')[0];
	const [exe, ...args] = fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0').filter(Boolean);
	const page = async name => { await settle(p); flush('  ' + name); const l = await p.evaluate(() => document.body.innerText.split('\n').map(s => s.trim()).filter(Boolean)); for (const x of new Set(l)) if (!/ago$|^[+-]?\d+ (ms|dB)|^\d+$/.test(x)) console.log('      ' + x.slice(0, 160)); };
	await go(p, 'relay_connections'); forget();
	process.kill(pid); await wait(p, 6000); console.log('## the server is gone'); await page('connections');
	for (const tab of TABS.concat('language')) { forget(); await p.locator('#settings-tab-' + tab).click(); await wait(p, 1500); await settle(p); flush('  ' + tab); await show(p); for (const [name, act] of acts[tab] || []) { await step(p, name, () => act(p)); await back(p, tab); } }
	for (let i = 0; i < 3 && await p.locator('[role=dialog]:visible').count(); i++) { await p.keyboard.press('Escape'); await wait(p, 700); }
	forget(); await page('without the settings');
	spawn(exe, args, {detached: true, stdio: 'ignore'}).unref();
	await wait(p, 20000); console.log('## the server is back'); await page('home');
	await go(p, 'relay_connections'); forget(); await page('connections');
	await p.close_(); process.exit(0);
};
