// Every button of the settings pages, by clicks: what each sends, shows and opens. What it opened is closed again.
// node drive-buttons.js <port> [<tab>,<tab>...]
const {open} = require('./rig/lib.js');
const {MENU, DIALOG, listen, wait, flush, back, go, step, forget} = require('./drive.js');
const port = +process.argv[2], only = (process.argv[3] || '').split(',').filter(Boolean);
// The buttons of the page itself: not the menu at the left, the search and the way out.
const PAGE = '[role=dialog]:visible >> css=button:visible:not([id*=settings-tab-]):not([role=treeitem]):not([role=switch]):not([role=radio]):not([role=combobox])';
const names = p => p.locator(PAGE).evaluateAll(l => l.map(e => ({name: (e.getAttribute('aria-label') || e.innerText || '').replace(/\s+/g, ' ').slice(0, 60), menu: e.getBoundingClientRect().left < Math.max(...[...document.querySelectorAll('[id^=settings-tab-],[id^=guild-settings-tab-]')].map(t => t.getBoundingClientRect().right)), off: e.disabled || e.getAttribute('aria-disabled') === 'true'})));
const edge = p => p.locator(MENU).evaluateAll(l => Math.max(...l.map(t => t.getBoundingClientRect().right)));
const SKIP = /^(close|clear search|search|log out|sign out)$/i;
const MANY = /^(Edit colour for|Reset |Copy |Edit )/; // of a long list the first four say enough
const opened = p => p.locator(DIALOG).last().evaluate(d => [...d.querySelectorAll('button,input,textarea,[role=switch],[role=radio],[role=combobox]')].filter(e => e.offsetParent).map(e => `${e.getAttribute('role') || e.tagName.toLowerCase()} ${(e.getAttribute('aria-label') || e.innerText || e.placeholder || '').replace(/\s+/g, ' ').slice(0, 50)}${e.disabled ? ' off' : ''}`)).catch(() => []);
(async () => {
	const p = await open('Alex', port); listen(p); await p.reload(); await wait(p, 4000);
	for (const tab of only) {
		forget(); await go(p, tab); flush('## ' + tab);
		// What is folded away counts too.
		await p.locator(PAGE).evaluateAll((l, edge) => { for (const e of l) if (e.innerText.trim() && e.getAttribute('aria-expanded') === 'false' && e.getBoundingClientRect().left >= edge) e.click(); }, await edge(p));
		await wait(p, 500); forget();
		const all = await names(p);
		const drawn = {};
		for (let i = 0; i < all.length; i++) {
			const {name, menu, off} = all[i]; if (menu || SKIP.test(name)) continue; const kind = name.match(MANY)?.[0]; if (kind && (drawn[kind] = (drawn[kind] || 0) + 1) > 4) continue;
			if (off) { console.log(`  off ${name}`); continue; }
			const now = await names(p); let at = now[i]?.name === name ? i : now.findIndex(b => b.name === name); if (at < 0) { console.log(`  gone ${name}`); continue; }
			const files = []; const pick = c => files.push(c); p.on('filechooser', pick);
			const before = await p.locator(DIALOG).count();
			await step(p, `[${name}]`, () => p.locator(PAGE).nth(at).click({timeout: 3000}));
			p.off('filechooser', pick); if (files.length) console.log('      asks for a file');
			if (await p.locator(DIALOG).count() > before) for (const c of await opened(p)) console.log('      in it: ' + c);
			for (const m of await p.locator('[role=menu]:visible [role^=menuitem]').allInnerTexts()) console.log('      menu: ' + m.replace(/\s+/g, ' '));
			if (await p.locator('[role=menu]:visible').count()) { await p.keyboard.press('Escape'); await wait(p); }
			await back(p, tab);
		}
	}
	await p.close_(); process.exit(0);
})().catch(e => { console.log('STOPPED', e.stack); process.exit(1); });
