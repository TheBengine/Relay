// Whole errands in Relay's own screens: opening a history backup, moving to another PC, inviting,
// joining, setting a server up, and reporting someone. The rig is started with SEED_PROTECTED=1. node drive-flows.js <port>
const {open} = require('./rig/lib.js');
const {screens, helpers: {pick}} = require('./screens.js');
const {DIALOG, listen, wait, settle, flush, back, go, step, text, forget} = require('./drive.js');
const box = p => p.locator(DIALOG).last();
const press = (p, n) => box(p).getByRole('button', {name: n}).first().click({timeout: 5000});
const long = 'a very long passphrase 2026';
(async () => {
	const p = await open('Alex', +process.argv[2]); p.setDefaultTimeout(6000); listen(p); await p.reload(); await wait(p, 4000);
	p.on('download', d => console.log('      saved ' + d.suggestedFilename().replace(/\d+/g, '#')));
	const part = async (name, run) => { forget(); console.log('## ' + name); try { await run(); } catch (e) { console.log('FAILED ' + e.message.split('\n')[0].slice(0, 200)); } await settle(p); flush('  after'); };
	const unfold = async () => { const l = box(p).locator('[class*=titleButton][aria-expanded=false]:visible'); while (await l.count()) { await l.first().click(); await wait(p, 700); } };
	await part('encryption', async () => {
		await go(p, 'relay_encryption'); await step(p, 'unfolded', async () => { await unfold(); await wait(p, 800); });
	});
	await part('backup', async () => {
		const first = box(p).getByLabel('Backup passphrase');
		const can = async () => console.log('      ' + (await box(p).getByRole('button', {name: /history backup/}).evaluateAll(l => l.map(e => e.innerText + (e.disabled ? ' off' : ' on')).join(', '))));
		await can(); await step(p, 'short', () => first.fill('short')); await can();
		await step(p, 'long', () => first.fill(long)); await can();
		await step(p, 'open one there is not', async () => { await press(p, 'Open history backup'); await wait(p, 1500); });
	});
	await part('another PC', async () => {
		const code = box(p).getByPlaceholder('Transfer code from your new PC');
		await step(p, 'a wrong code', async () => { await code.fill('nonsense'); await press(p, 'Approve and send history'); await wait(p, 900); });
		await step(p, 'new PC', async () => { await press(p, 'This is my new PC'); await wait(p, 900); });
		await step(p, 'receive', async () => { await press(p, 'Receive history'); await wait(p, 1500); });
		await step(p, 'cancel', async () => { await press(p, 'Cancel transfer'); await wait(p, 900); });
	});
	await part('invite', async () => {
		await go(p, 'relay_help'); await step(p, 'open', async () => { await press(p, 'Invite friends'); await wait(p, 2000); });
		await step(p, 'copy', () => press(p, /^Copy/)); const link = await p.evaluate(() => navigator.clipboard.readText()); console.log('      copied ' + link.slice(0, 30));
		await step(p, 'done', () => press(p, 'Done')); await back(p, 'relay_help');
		await step(p, 'join', async () => { await press(p, 'Join with an invitation'); await wait(p, 900); });
		await step(p, 'nonsense', async () => { await box(p).locator('input,textarea').first().fill('nonsense'); await press(p, 'Join server'); await wait(p, 1200); });
		await step(p, 'another one', async () => { await press(p, 'Use another invitation'); await wait(p, 900); });
		await step(p, 'the own server', async () => { await box(p).locator('input,textarea').first().fill(link); await press(p, 'Join server'); await wait(p, 4000); });
		await back(p, 'relay_help');
	});
	await part('a server on this PC', async () => {
		await go(p, 'relay_connections'); await step(p, 'open', async () => { await press(p, 'Host a server on this PC'); await wait(p, 900); });
		await step(p, 'without encryption', () => box(p).getByRole('radio', {name: /encryption off/}).click());
		await step(p, 'tailscale', () => box(p).getByRole('radio', {name: /With Tailscale/}).click());
		await step(p, 'create', async () => { await press(p, 'Create server'); await wait(p, 2500); });
		await back(p, 'relay_connections');
	});
	await part('sign out and remove', async () => {
		await step(p, 'remove', async () => { await press(p, 'Remove'); await wait(p, 600); });
		await step(p, 'sure', async () => { await press(p, 'Remove from this PC'); await wait(p, 1500); });
		await back(p, 'relay_connections');
	});
	await part('report', async () => {
		for (let i = 0; i < 4 && await p.locator(DIALOG).count(); i++) { await p.keyboard.press('Escape'); await wait(p, 800); }
		await screens['people/report-last'](p); await settle(p); flush('  the last step'); for (const l of new Set(await text(p))) console.log('      ' + l.slice(0, 160));
		await step(p, 'send', async () => { await box(p).getByRole('button', {name: /submit|send|report/i}).last().click(); await wait(p, 1500); });
	});
	await p.close_(); process.exit(0);
})().catch(e => { console.log('STOPPED', e.stack); process.exit(1); });
