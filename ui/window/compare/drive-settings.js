// Every switch, choice, list and slider of the settings window, by clicks: what the window sends, what it then shows, and
// what is left after a reload.
// node drive-settings.js <port> [<tab>,<tab>...]
const {open} = require('./rig/lib.js');
const port = +process.argv[2], only = (process.argv[3] || '').split(',').filter(Boolean);
const {listen, wait, flush, look, nth, changes, back, go, step, forget} = require('./drive.js');

(async () => {
	const p = await open('Alex', port); listen(p); await p.reload(); await wait(p, 4000);
	let tabs = only;
	if (!only.length) { await go(p, 'privacy_safety'); tabs = (await p.evaluate(() => [...document.querySelectorAll('[id^=settings-tab-]')].map(e => e.id.slice(13)))).filter(t => !t.startsWith('sections-')); }
	for (const tab of tabs) {
		forget(); await go(p, tab); flush('## ' + tab);
		const first = await look(p); for (const c of first) console.log(`  has ${c.role} ${c.name} = ${c.on}${c.off ? ' off' : ''}`);
		const left = {};
		for (let i = 0; i < first.length; i++) {
			const c = first[i], now = (await look(p))[i]; if (c.off || !now || now.off || now.name !== c.name) { if (!c.off) console.log(`  skipped ${c.role} ${c.name}`); continue; }
			const click = () => nth(p, i).click({timeout: 4000, force: true});
			if (c.role === 'switch' || c.role === 'checkbox') { await step(p, `${c.name}: press`, click); await back(p, tab); await step(p, `${c.name}: press again`, click); await back(p, tab); }
			else if (c.role === 'radio') { if (c.on !== 'true') { await step(p, `${c.name}: choose`, click); await back(p, tab); } const j = first.findIndex((x, k) => x.role === 'radio' && x.on === 'true' && k >= i - 12 && k <= i + 12); if (!left[j] && first[i + 1]?.role !== 'radio' && j >= 0) { left[j] = 1; } }
			else if (c.role === 'slider' || c.role === 'range') { await step(p, `${c.name}: one step up`, async () => { await nth(p, i).focus(); await p.keyboard.press('ArrowRight'); }); await step(p, `${c.name}: one step down`, async () => { await nth(p, i).focus(); await p.keyboard.press('ArrowLeft'); }); }
			else if (c.role === 'combobox') {
				await step(p, `${c.name}: open`, click);
				const o = p.locator('[role=option]:visible'); const n = await o.count(); console.log('      choices ' + (await o.allInnerTexts()).map(x => x.replace(/\s+/g, ' ')).join(' | ').slice(0, 600));
				const was = await o.evaluateAll(l => l.findIndex(e => e.getAttribute('aria-selected') === 'true'));
				if (n > 1) { await step(p, `${c.name}: choose the last`, () => o.last().click({timeout: 4000})); if (was >= 0) { await click(); await wait(p); await step(p, `${c.name}: choose what it was`, () => o.nth(was).click({timeout: 4000})); } } else { await p.keyboard.press('Escape'); await wait(p); }
				await back(p, tab);
			}
		}
		// Everything is turned to what it was not, and must stand after a reload.
		await go(p, tab); let l = await look(p);
		for (let i = 0; i < l.length; i++) { const c = l[i]; if (c && c.role === 'switch' && !c.off) { await nth(p, i).click({timeout: 4000, force: true}).catch(() => {}); await wait(p, 150); await back(p, tab); l = await look(p); } }
		await wait(p, 1500); forget(); const kept = await look(p);
		await p.reload(); await wait(p, 4500); forget(); await go(p, tab); forget();
		console.log('  after a reload'); for (const c of changes(kept, await look(p))) console.log('      ' + c);
		for (const c of await look(p)) console.log(`      ${c.role} ${c.name} = ${c.on}${c.off ? ' off' : ''}`);
	}
	await p.close_(); process.exit(0);
})().catch(e => { console.log('STOPPED', e.stack); process.exit(1); });
