// The window by keyboard alone: what has the focus after every key, and the names a screen reader gets.
//   node keys.js --base http://127.0.0.1:53101 --out own.txt [--only shortcut]
// Run it against both windows (each with a rig of its own, see rig/up.sh) and diff the two files.
const fs = require('fs');
const {open} = require('./rig/lib.js');
const {screens, helpers: H} = require('./screens.js');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i < 0 ? d : process.argv[i + 1]; };
const out = [], only = arg('only', '');
const ids = new Map();
const clean = s => String(s).replace(/http:\/\/127\.0\.0\.1:\d+/g, '').replace(/\d{15,}/g, m => { if (!ids.has(m)) ids.set(m, 'id' + (ids.size + 1)); return ids.get(m); })
	.replace(/[0-9a-f]{8}-[0-9a-f-]{27}/g, '#').replace(/:r[0-9a-z]+:|«\w+»|floating-ui-\d+/g, 'ID').replace(/\b\d{1,2}[:.]\d\d(:\d\d)?( [AP]M)?\b/g, 'TIME').replace(/\b\d+ (seconds?|minutes?) ago/g, 'AGO');
const focus = p => p.evaluate(() => {
	let e = document.activeElement; if (!e || e === document.body) return 'body';
	const name = e.getAttribute('aria-label') || (e.getAttribute('aria-labelledby') || '').split(' ').map(i => document.getElementById(i)?.textContent || '').join(' ').trim() || e.getAttribute('placeholder') || e.textContent.trim();
	const active = e.getAttribute('aria-activedescendant'), on = active && document.getElementById(active);
	return [e.tagName.toLowerCase(), e.getAttribute('role') || '-', JSON.stringify(name.replace(/\s+/g, ' ').slice(0, 60)), e.getAttribute('data-flx') || '-', e.matches(':focus-visible') ? 'ring' : 'no-ring', 'tab=' + e.tabIndex,
		...['aria-expanded', 'aria-selected', 'aria-checked', 'aria-pressed', 'aria-current'].filter(a => e.hasAttribute(a)).map(a => a.slice(5) + '=' + e.getAttribute(a)),
		...(on ? ['active=' + on.textContent.replace(/\s+/g, ' ').slice(0, 40)] : [])].join(' ');
});
const layers = p => p.evaluate(() => {
	const seen = [...document.querySelectorAll('[role=dialog],[role=alertdialog],[role=menu],[role=listbox],[role=tooltip]')].filter(e => e.getClientRects().length);
	return seen.map(e => e.getAttribute('role') + ':' + (e.getAttribute('aria-label') || e.textContent).replace(/\s+/g, ' ').trim().slice(0, 40)).join(' + ');
});
const say = s => out.push(clean(s));
// Presses keys one by one and says where that leads.
const keys = async (p, list, ms = 260) => {
	for (const k of list) {
		k.length > 1 && k.startsWith('"') ? await p.keyboard.type(k.slice(1), {delay: 25}) : await p.keyboard.press(k);
		await p.waitForTimeout(ms);
		const l = await layers(p);
		say(`  ${k.padEnd(12)} ${await focus(p)}${l ? '  || ' + l : ''}`);
	}
};
const times = (k, n) => Array(n).fill(k);
const start = async p => { await p.evaluate(() => document.activeElement?.blur()); await p.mouse.move(720, 899); };
const go = {
	'tab/friends': async p => { await H.home(p); await start(p); await keys(p, [...times('Tab', 45), ...times('Shift+Tab', 8)]); },
	'tab/channel': async p => { await H.channel(p, 'general'); await start(p); await keys(p, [...times('Tab', 60), ...times('Shift+Tab', 10)]); },
	'tab/dm': async p => { await H.openDm(p, 'Mira'); await start(p); await keys(p, times('Tab', 45)); },
	'tab/settings': async p => { await H.settings(p); await keys(p, [...times('Tab', 40), 'Escape']); },
	'tab/voice-settings': async p => { await H.settings(p, 'voice_video').catch(() => {}); await keys(p, [...times('Tab', 40), 'Escape']); },
	'tab/community-settings': async p => { await H.guildSettings(p, 'overview').catch(() => {}); await keys(p, [...times('Tab', 30), 'Escape', 'Escape']); },
	'sections/F6': async p => { await H.channel(p, 'general'); await start(p); await keys(p, [...times('F6', 8), ...times('Shift+F6', 8)]); },
	'arrows/rail': async p => { await H.channel(p, 'general'); await start(p); await keys(p, ['Tab', 'Tab', ...times('ArrowDown', 6), ...times('ArrowUp', 3), 'Home', 'End']); },
	'arrows/channel-list': async p => { await H.channel(p, 'general'); await H.item(p, 'general').locator('[data-flx="app.generic-channel-item.focus-target"]').first().focus(); await keys(p, [...times('ArrowDown', 5), ...times('ArrowUp', 3), 'Home', 'End', 'Shift+F10', 'ArrowDown', 'ArrowDown', 'Escape']); },
	'arrows/messages': async p => { await H.channel(p, 'general'); await H.editor(p).click(); await keys(p, ['Escape', 'Shift+Tab', ...times('ArrowUp', 5), 'ArrowDown', 'Home', 'End', 'Shift+F10', 'ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowLeft', 'Escape', 'Escape']); },
	'arrows/members': async p => { await H.channel(p, 'general'); const m = p.locator('[data-flx*="member-list"][role=button]:visible,[data-flx*="member-list-item"]:visible').first(); if (await m.count()) await m.focus(); await keys(p, [...times('ArrowDown', 3), 'ArrowUp', 'Enter', 'Tab', 'Escape', 'Shift+F10', 'ArrowDown', 'Escape']); },
	'menu/community': async p => { await H.guild(p); await H.flx(p, 'app.guild-header-shell.button.context-menu-wrapper').focus(); await keys(p, ['Enter', 'ArrowDown', 'ArrowDown', 'End', 'ArrowDown', 'Home', 'ArrowUp', '"in', 'Escape']); },
	'menu/user-area': async p => { await H.home(p); await H.flx(p, 'app.user-area.user-area-inner.focus-ring-wrapper').locator('button,[role=button]').or(H.flx(p, 'app.user-area.user-area-inner.focus-ring-wrapper')).first().focus(); await keys(p, ['Enter', 'Tab', 'Tab', 'Tab', 'ArrowDown', 'Escape']); },
	'menu/mute': async p => { await H.home(p); await H.flx(p, 'app.user-area.user-area-inner.control-button.mute').focus(); await keys(p, ['Shift+F10', 'ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'Escape', 'Tab', 'Tab', 'Enter', 'Escape']); },
	'dialog/create-channel': async p => { await H.guild(p); await H.flx(p, 'app.guild-header-shell.button.context-menu-wrapper').focus(); await keys(p, ['Enter']); await H.pick(p, /^Create channel/); await keys(p, [...times('Tab', 12), 'Shift+Tab', 'Escape']); },
	'dialog/add-community': async p => { await H.home(p); await p.keyboard.press('Control+Shift+N'); await p.waitForTimeout(700); await keys(p, [...times('Tab', 8), 'Escape']); },
	'dialog/create-dm': async p => { await H.home(p); await H.flx(p, 'channel.direct-message.dm-list.dm-create-button.open-create-dm-modal').focus(); await keys(p, ['Enter', '"mi', 'ArrowDown', 'Enter', 'Tab', 'Tab', 'Tab', 'Escape'], 500); },
	'switcher': async p => { await H.channel(p, 'general'); await H.editor(p).click(); await keys(p, ['Control+K', 'ArrowDown', 'ArrowDown', 'ArrowUp', '"plan', 'Enter'], 600); say('  at ' + new URL(p.url()).pathname); },
	'composer': async p => { await H.channel(p, 'general'); await H.editor(p).click(); await keys(p, ['"@mi', 'ArrowDown', 'ArrowUp', 'Tab', 'Control+A', 'Delete', '":smi', 'ArrowDown', 'Escape', 'Control+A', 'Delete', '"/', 'ArrowDown', 'Escape', 'Control+A', 'Delete', 'Control+E', '"wave', 'ArrowRight', 'Escape', 'Tab', 'Tab', 'Tab', 'Shift+Tab'], 500); },
	'search': async p => { await H.channel(p, 'general'); await start(p); await keys(p, ['Control+F', '"the', 'ArrowDown', 'ArrowDown', 'Escape', 'Escape', 'Tab'], 600); },
	'lists/select': async p => { await H.settings(p, 'language').catch(() => {}); const c = p.locator('[role=combobox]:visible,[role=radio]:visible').first(); if (await c.count()) await c.focus(); await keys(p, ['ArrowDown', 'ArrowDown', 'ArrowUp', 'Escape', 'Escape'], 400); },
	'expressions': async p => { await H.channel(p, 'general'); await H.editor(p).click(); await keys(p, ['Control+E', 'Tab', 'Tab', 'ArrowRight', 'ArrowDown', 'Shift+Tab', 'Escape', 'Control+G', 'Tab', 'Escape', 'Control+S', 'Tab', 'Escape'], 600); },
};
// Every shortcut with a combination of its own, each from the same place.
const combos = ['Control+/', 'Alt+ArrowUp', 'Alt+ArrowDown', 'Alt+ArrowLeft', 'Alt+ArrowRight', 'Alt+Shift+ArrowUp', 'Alt+Shift+ArrowDown', 'Control+Alt+ArrowUp', 'Control+Alt+ArrowDown', 'Control+Alt+Shift+ArrowUp', 'Control+Alt+Shift+ArrowDown', 'Control+Alt+Shift+V', 'Control+Alt+ArrowRight', 'Control+Tab', 'Control+Shift+Tab', 'Control+1', 'Control+2', 'Control+9', 'Control+K', 'Control+Shift+N', 'Control+D', 'Shift+Escape', 'Escape', 'Control+Shift+T', 'Control+P', 'Control+I', 'Control+Shift+E', 'Control+U', 'Control+E', 'Control+G', 'Control+S', 'Control+Shift+U', 'Control+F', 'Control+Shift+F', 'Control+H', 'Control+Shift+H', 'Control+,', 'Control+B', 'Control+Shift+M', 'Control+Shift+D', 'Control+Enter', 'Control+\'', 'Control+[', 'Control+]', 'Control+=', 'Control+-', 'Control+0', 'Control+R', 'Control+Shift+S', 'Control+Shift+C', 'Control+Shift+Alt+C', 'Control+Shift+O', 'Control+Shift+L', 'Control+Shift+G', 'Control+Shift+P', 'Control+Shift+K', 'Control+Shift+I', 'F1', 'PageUp', 'PageDown', 'Shift+PageUp', 'Shift+PageDown', 'x'];
const messageKeys = ['e', 'Backspace', 'p', '+', 'r', 'f', 's', 'Control+C', 'Alt+Enter', 'Escape', 'Enter', 'c', 't', 'Delete'];
const state = async p => `${new URL(p.url()).pathname} | ${await focus(p)} | ${await layers(p)} | panes ${await p.evaluate(() => [...document.querySelectorAll('aside,[role=complementary],[role=region],[role=search]')].filter(e => e.getClientRects().length).map(e => (e.getAttribute('aria-label') || e.tagName).slice(0, 30)).join(','))} | muted ${await p.locator('[data-flx="app.user-area.user-area-inner.control-button.mute"]').first().getAttribute('aria-label').catch(() => '-')} | ${await p.locator('[data-flx*="toast"]:visible').allInnerTexts().then(t => t.join('/').slice(0, 80))}`;
for (const c of combos) go['shortcut/' + c] = async p => { await H.channel(p, 'planning'); await H.channel(p, 'general'); await start(p); await p.keyboard.press(c); await p.waitForTimeout(800); say('  ' + await state(p)); await p.keyboard.press('Escape'); await p.waitForTimeout(300); say('  Escape ' + await state(p)); if (/Shift\+[MD]$/.test(c)) await p.keyboard.press(c); };
for (const c of messageKeys) go['message-key/' + c] = async p => { await H.channel(p, 'general'); await p.locator('[data-message-id]:visible').last().focus(); say('  at ' + await focus(p)); await p.keyboard.press(c); await p.waitForTimeout(700); say('  ' + await state(p)); await p.keyboard.press('Escape'); await p.waitForTimeout(300); say('  Escape ' + await state(p)); };
const named = ['friends/online', 'friends/add-friend', 'friends/row-menu', 'dm/conversation', 'community/channel-list', 'community/rail-menu', 'messages/hover-actions', 'messages/context-menu', 'composer/emoji-picker', 'people/user-area-popout', 'search/results', 'settings/', 'community-settings/', 'channel-settings/', 'voice/'];
for (const n of Object.keys(screens)) if (named.some(s => n.startsWith(s))) go['names/' + n] = async p => { await screens[n](p, {}); await p.waitForTimeout(300); say(await p.locator('body').ariaSnapshot()); };
(async () => {
	const p = await open('Alex', +new URL(arg('base', 'http://127.0.0.1:53101')).port, {len: 300}); p.setDefaultTimeout(6000);
	await screens['start/encryption-accepted'](p, {}).catch(() => {});
	for (const n of Object.keys(go).filter(n => only.split(',').some(o => n.startsWith(o)))) {
		out.push('## ' + n); const at = p.log.length;
		let timer; await Promise.race([go[n](p), new Promise((_, j) => { timer = setTimeout(() => j(new Error('over 60 s')), 60000); })]).catch(async e => { say('  FAILED ' + e.message.split('\n')[0].slice(0, 160)); await p.reload(); await p.waitForTimeout(4000); }); clearTimeout(timer);
		for (const l of p.log.slice(at)) if (l.k !== 'slow') out.push('  !! ' + clean(l.t).slice(0, 200));
		fs.writeFileSync(arg('out', 'keys.txt'), out.join('\n') + '\n');
	}
	process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
