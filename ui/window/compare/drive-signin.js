// First start and sign-in, signed out: every step of screens-account.js with what it sends and shows, and the wrong answers.
// The rig is rig/qa.py. node drive-signin.js <port> [last], where `last` leaves the steps of screens-account.js out.
const {open} = require('./rig/lib.js');
const {screens} = require('./screens-account.js');
const {DIALOG, listen, wait, settle, flush, text, step} = require('./drive.js');
const {helpers: {flx}} = require('./screens.js');
const box = p => p.locator(DIALOG).last();
const button = (p, n) => box(p).getByRole('button', {name: n, exact: true}).last();
const user = p => box(p).locator('input:not([type=password]):not([type=checkbox])').first();
const password = p => box(p).locator('input[type=password]').first();
const page = p => p.evaluate(() => document.body.innerText.split('\n').map(s => s.trim()).filter(Boolean));
(async () => {
	const p = await open('Alex', +process.argv[2], {nologin: true}); p.setDefaultTimeout(12000); listen(p);
	const names = Object.keys(screens).filter(n => n.startsWith('account/') && !/signed-in|settings-|no-community/.test(n));
	for (const name of process.argv[3] === 'last' ? [] : names) {
		let fault = ''; try { await screens[name](p); } catch (e) { fault = ' FAILED ' + e.message.split('\n')[0].slice(0, 160); }
		await settle(p); flush('## ' + name + fault); for (const l of new Set(await page(p))) console.log('      ' + l);
	}
	console.log('## refused, then right');
	await screens['account/server-sign-in-found'](p); await settle(p); flush('  found');
	const off = async () => console.log('      sign in is ' + (await button(p, 'Sign in').isDisabled() ? 'off' : 'on'));
	await off(); await user(p).fill('Mira'); await off();
	await step(p, 'enter without a password', () => password(p).press('Enter'));
	await password(p).fill('wrong-password'); await off();
	await step(p, 'enter with a wrong one', async () => { await password(p).press('Enter'); await wait(p, 1500); });
	await step(p, 'writing again', () => password(p).fill('wrong'));
	await step(p, 'a short one', async () => { await button(p, 'Sign in').click(); await wait(p, 1500); });
	await step(p, 'someone who is not there', async () => { await user(p).fill('Nobody'); await password(p).fill('wrong-password'); await button(p, 'Sign in').click(); await wait(p, 1500); });
	await user(p).fill('Mira'); await password(p).fill('Only-For-This-Test-2026!');
	await step(p, 'the right one', async () => { await button(p, 'Sign in').click(); await p.waitForURL(u => u.pathname.startsWith('/channels'), {timeout: 20000}); await wait(p, 3000); });
	console.log('      at ' + new URL(p.url()).pathname.replace(/\d{15,}/g, '#')); for (const l of new Set(await page(p))) console.log('      ' + l);
	await p.close_(); process.exit(0);
})().catch(e => { console.log('STOPPED', e.stack); process.exit(1); });
