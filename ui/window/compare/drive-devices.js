// The Encryption page with everything a PC without Relay's key store never shows: people whose codes changed, comparing codes,
// a backup being made and read, history going to a new PC. Relay's core is played here: its answers and events are made up,
// so this compares the windows and says nothing about the core. node drive-devices.js <port>
const {open} = require('./rig/lib.js');
const {DIALOG, listen, wait, settle, flush, back, go, step, text, forget} = require('./drive.js');
const code = c => c.repeat(64), long = 'a very long passphrase 2026';
const device = (index, c, more) => ({index, device_id: 'device-' + c, security_code: code(c), label: 'Trusted', tone: 'neutral', note: null, verified: false, needs_review: false, ...more});
const people = [
	{user_id: '101', name: 'Jonas', label: 'New code', tone: 'bad', needs_review: true, action: 'Review', devices: [device(1, 'A', {label: 'New security code', tone: 'bad', note: 'Accept it before you go on.', needs_review: true}), device(2, 'B', {})]},
	{user_id: '102', name: 'Sara', label: 'Verified', tone: 'good', needs_review: false, action: 'Show devices', devices: [device(1, 'C', {label: 'Verified', tone: 'good', verified: true})]},
];
const answers = {
	'e2ee.status': () => ({connected: true, open_mode: false, heading: 'Encryption is on', summary: {kind: 'needs_review', tone: 'bad', title: 'A code changed', description: 'Look at it before you send more.', can_show_own_code: true}, problem: null, detail: 'Two people.', own: {device_id: 'device-own', security_code: code('D'), card: 'card-of-mine'}, notices: [{device_id: 'device-B', title: 'New device', body: 'Jonas has a new device.'}], history: {archived_bytes: 95, byte_limit: 100, segments: 1, segment_limit: 10, records: 7}}),
	'e2ee.people': () => ({people}),
	'e2ee.devices': () => ({own: [{device_id: 'device-own', security_code: code('D'), current: true, label: 'This device'}, {device_id: 'device-old', security_code: code('E'), current: false, label: 'Old PC'}], identities: [{name: 'Jonas', index: 1, user_id: '101', device_id: 'device-A', security_code: code('A')}]}),
	'protection.get': () => ({level: 'protected', revision: 3, standing: 'protected', owner: true, title: 'Protected', description: 'Everything is encrypted.'}),
	'e2ee.transfer.get': () => ({available: true, unavailable_reason: null, code: null, pending: false, sending: false, result: null}),
	'e2ee.backup.messages': m => ({total: 60, rows: [0, 1].map(i => ({sequence: i + 1, content: 'Saved ' + (m.query || 'words') + ' ' + m.page, attachments: i ? ['picture.png'] : [], author_id: '101', scope: 'general'}))}),
	'e2ee.verify.get': m => ({name: 'Jonas', devices: [{index: 1, device_id: 'device-A', fingerprint: code('A'), rows: ['11111 22222 33333', '44444 55555 66666']}, {index: 2, device_id: 'device-B', fingerprint: code('B'), rows: null}].filter(d => !m.device_id || d.device_id === m.device_id)}),
};
(async () => {
	const p = await open('Alex', +process.argv[2]); p.setDefaultTimeout(2500); listen(p);
	let tell, refused = null;
	await p.routeWebSocket(/__relay\/host/, ws => {
		const core = ws.connectToServer(); const say = value => ws.send(JSON.stringify({kind: 'deliver', value})); tell = (topic, value) => say({kind: 'event', topic, value});
		ws.onMessage(t => {
			let m = {}; try { m = JSON.parse(t); } catch { }
			if (m.op !== 'relay.invoke' || !/^(e2ee|protection)\./.test(m.method)) return core.send(t);
			if (!/\.get$|status$|people$|devices$/.test(m.method) || refused) console.log('    asks ' + m.method + ' ' + JSON.stringify(Object.entries(m.params || {}).sort()));
			if (refused && !answers[m.method]) return say({kind: 'result', id: m.id, ok: false, error: {code: 'failed', field: refused, message: 'Not today.'}});
			say({kind: 'result', id: m.id, ok: true, value: answers[m.method]?.(m.params || {}) ?? {}});
		});
		core.onMessage(t => { if (!/"topic":\s*"(e2ee|protection)/.test(String(t))) ws.send(t); }); // Its own events would come at any time.
	});
	await p.reload(); await wait(p, 4000);
	const box = () => p.locator(DIALOG).last(), at = 'relay_encryption';
	const press = (name, n = 0) => box().getByRole('button', {name, exact: typeof name === 'string'}).nth(n).click();
	const now = async (name, topic, value) => step(p, name, async () => { if (topic === 'e2ee.transfer') answers['e2ee.transfer.get'] = () => value; tell(topic, value); await wait(p, 500); });
	const can = async name => console.log('      ' + (await box().getByRole('button', {name}).evaluateAll(l => l.map(e => e.innerText + (e.disabled || e.getAttribute('aria-disabled') === 'true' ? ' off' : ' on')).join(', '))));
	const part = async (name, run) => { forget(); console.log('## ' + name); try { await run(); } catch (e) { console.log('FAILED ' + e.message.split('\n')[0].slice(0, 200)); } await settle(p); flush('  after'); await back(p, at); };
	await part('the page', async () => {
		await go(p, at); const l = box().locator('[class*=titleButton][aria-expanded=false]:visible'); while (await l.count()) { await l.first().click(); await wait(p, 700); }
		for (const s of await text(p)) console.log('      ' + s.slice(0, 160));
		await step(p, 'a notice', () => press('OK')); await step(p, 'refresh', () => press('Refresh devices')); await step(p, 'my code', () => press('Show my security code'));
	});
	await part('people', async () => {
		await step(p, 'review', () => press('Review changes'));
		await step(p, 'show', () => press('Show devices'));
		await step(p, 'accept', () => press('Accept new code')); await can(/Accept|Compare|Remove verified/);
		await now('the core tells', 'e2ee', {}); await can(/Accept|Compare|Remove verified/);
		await step(p, 'remove the mark', () => press('Remove verified mark')); await now('the core tells', 'e2ee', {});
		await step(p, 'paste', async () => { await box().locator('summary').first().click(); await box().getByPlaceholder(/Paste their security code/).first().fill('ABC'); await press('Verify device'); }); await now('the core tells', 'e2ee', {});
		refused = 'pasted'; await step(p, 'paste, refused', async () => { await box().getByPlaceholder(/Paste their security code/).first().fill('ABC'); await press('Verify device'); }); refused = null;
	});
	await part('comparing', async () => {
		await step(p, 'open', () => press('Compare security code')); await step(p, 'they differ', () => press('They don\'t match')); await step(p, 'close', () => press('Close', 0));
		await back(p, at); await step(p, 'open', () => press('Compare security code'));
		refused = 'fingerprint'; await step(p, 'refused', () => press('They match')); refused = null; await step(p, 'they match', () => press('They match'));
		await step(p, 'without numbers', () => press('Compare security code', 1));
	});
	await part('backup', async () => {
		const first = box().getByLabel('Backup passphrase'), again = box().getByLabel(/Repeat passphrase/), these = /history backup/;
		await can(these); await step(p, 'long', () => first.fill(long)); await can(these); await step(p, 'another', () => again.fill('something else')); await can(these);
		await step(p, 'the same', () => again.fill(long)); await can(these); await step(p, 'create', () => press('Create history backup'));
		await now('busy', 'e2ee.backup', {pending: true}); await can(these); await now('made', 'e2ee.backup', {pending: false, result: {ok: true, message: 'The backup is saved.'}});
		await step(p, 'open', async () => { await first.fill(long); await press('Open history backup'); }); await now('wrong', 'e2ee.backup', {pending: false, result: {ok: false, message: 'Wrong passphrase.'}});
		await now('opened', 'e2ee.backup', {pending: false, result: {ok: true, message: 'Opened.'}, opened: {created_at: '2026-12-20T10:00:00Z', server_id: 's', user_id: '1'}});
		await step(p, 'show', async () => { await press('Show saved history'); await wait(p, 800); });
		await step(p, 'search', async () => { await box().locator('input').first().fill('lunch'); await wait(p, 800); }); await step(p, 'further', () => press(/Next|Older|More/));
	});
	await part('transfer', async () => {
		const state = o => ({available: true, unavailable_reason: null, code: null, pending: false, sending: false, result: null, ...o});
		await can(/Approve|new PC/); await step(p, 'approve', async () => { await box().getByPlaceholder(/Transfer code/).fill('CODE'); await press('Approve and send history'); });
		await now('sending', 'e2ee.transfer', state({pending: true, sending: true})); await can(/Approve|new PC|Cancel/); await now('sent', 'e2ee.transfer', state({result: {ok: true, message: 'Sent.'}}));
		await step(p, 'new PC', () => press('This is my new PC')); await now('a code', 'e2ee.transfer', state({code: 'AAAA-BBBB'}));
		await step(p, 'receive', () => press('Receive history')); await now('receiving', 'e2ee.transfer', state({code: 'AAAA-BBBB', pending: true})); await can(/Receive|Cancel/);
		await step(p, 'cancel', () => press('Cancel transfer')); await now('not possible', 'e2ee.transfer', state({available: false, unavailable_reason: 'Not here.'}));
	});
	await part('protection', async () => {
		await step(p, 'turn off', () => press(/^Turn off end-to-end/)); await step(p, 'sure', () => press('Turn off for this community'));
		for (const standing of ['needs_decision', 'accepted']) {
			answers['protection.get'] = () => ({level: 'open', revision: 4, standing, owner: true, title: 'Open', description: 'Not encrypted.'}); await now(standing, 'e2ee', {});
			for (const name of ['Accept and continue', 'Keep my messages encrypted', 'Turn end-to-end encryption back on']) if (await box().getByRole('button', {name}).count()) await step(p, name, () => press(name));
		}
	});
	await part('own devices', async () => {
		for (const [name, typed, sure] of [[/^Revoke/, 'device-old', 'Revoke Device'], [/^Reset this/, 'RESET DEVICE', 'Reset Device']]) {
			await step(p, String(name), () => press(name)); await can(sure);
			await step(p, 'typed', () => box().locator('input').last().fill(typed)); await can(sure); await step(p, 'sure', () => press(sure)); await back(p, at);
		}
	});
	await p.close_(); process.exit(0);
})().catch(e => { console.log('STOPPED', e.stack); process.exit(1); });
