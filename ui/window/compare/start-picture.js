// The picture kept for the next start, in either window:
//   node compare/start-picture.js --base http://127.0.0.1:53101
// The server's answer with the messages is held back, so that the picture stays long enough to be used.
const {open} = require('./rig/lib.js');
const base = process.argv[process.argv.indexOf('--base') + 1] ?? 'http://127.0.0.1:53101';
let failed = 0;
const check = (what, ok, seen = '') => { failed += !ok; console.log(ok ? 'ok    ' : 'FAILED', what, ok ? '' : seen); };
(async () => {
	const p = await open('Alex', +new URL(base).port, {warn: true});
	await require('./screens.js').screens['start/encryption-accepted'](p, {});
	const field = '#root [data-channel-textarea]', frame = '#fluxer-boot-frame', written = () => p.locator(field).innerText().then(t => t.trim());
	let hold = 0;
	await p.route(/\/messages\?limit/, async route => { if (hold) await new Promise(r => setTimeout(r, hold)); await route.continue(); });
	const again = async () => { await p.waitForTimeout(7500); await p.reload({waitUntil: 'commit'}); await p.waitForSelector(frame, {timeout: 3000, state: 'attached'}).catch(() => {}); return await p.locator(frame).count() > 0; };
	const over = async () => { await p.waitForSelector(frame, {state: 'detached', timeout: 20000}); await p.waitForTimeout(700); };

	check('a picture shows at the next start', await again());
	await over();
	hold = 1500;
	await again(); const early = await p.screenshot(); await over(); await p.mouse.move(700, 5); const late = await p.screenshot();
	const differ = await p.evaluate(async files => {
		const [a, b] = await Promise.all(files.map(async file => {
			const image = await createImageBitmap(await (await fetch('data:image/png;base64,' + file)).blob()), canvas = new OffscreenCanvas(image.width, image.height).getContext('2d');
			canvas.drawImage(image, 0, 0); return canvas.getImageData(0, 0, image.width, image.height).data;
		}));
		let n = 0; for (let i = 0; i < a.length; i += 4) n += Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 24; return n;
	}, [early, late].map(file => file.toString('base64'))).catch(error => String(error).slice(0, 200));
	console.log('pixels that differ between the picture and the window:', differ);
	for (const [name, file] of Object.entries({early, late})) require('fs').writeFileSync(`/tmp/picture-${name}.png`, file);

	await again(); await p.keyboard.type('written early'); await over();
	check('what was written is in the text field', await written() === 'written early', await written());
	check('and the text field has the focus', await p.evaluate(f => document.querySelector(f)?.contains(document.activeElement), field));
	await p.keyboard.type(' and late');
	check('the cursor stands after it', await written() === 'written early and late', await written());
	await p.keyboard.press('Control+A'); await p.keyboard.press('Delete');

	const text = 'sent early ' + Date.now();
	await again(); await p.keyboard.type(text); await p.keyboard.press('Enter'); await over(); await p.waitForTimeout(1000);
	check('Enter sends it once', await p.locator('#root [role=article]').filter({hasText: text}).count() === 1);
	check('and empties the text field', await written() === '', await written());

	await again(); const at = await p.locator(frame + ' [data-flx="app.generic-channel-item.focus-target"][aria-label^="workshop"]').boundingBox();
	const before = p.url(); await p.mouse.click(at.x + 40, at.y + at.height / 2); await over(); await p.waitForTimeout(700);
	check('a click goes to the channel', p.url() !== before, p.url());
	// The present window hides its storage from the page, so only the Rust window is asked.
	const marks = 'relay:window-picture:accounts', kept = () => p.evaluate(m => window.localStorage?.getItem(m) ?? null, marks);
	if (await kept() !== null) {
		await p.evaluate(m => localStorage.setItem(m, JSON.stringify([...JSON.parse(localStorage.getItem(m)), 'somebody who signed out'])), marks);
		await p.reload(); await p.waitForTimeout(3000);
		check('who signed out keeps no picture', JSON.parse(await kept()).length === 1, await kept());
	}
	for (const line of p.log.filter(l => l.k !== 'slow' && !/unload|nothing fills/.test(l.t))) console.log(JSON.stringify(line));
	await p.close_(); process.exit(failed ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
