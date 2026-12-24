// The steps of real-call.js, in the order they are run: [name, what is done, seconds listened].
const {execSync} = require('child_process');
module.exports = ({LOOK, p, m, both, bar, press, tile, leave, share, watch, device, sound, results, x, PORT, wait, S, h}) => {
	const {flx, clean, home, guild, item, right, pick, openDm, settings} = h, join = q => S['voice/alone'](q);
	const user = (q, n) => q.locator('[data-flx^="app.user-area"]:visible').and(q.getByRole('button', {name: n})).first();
	const net = on => execSync(`iptables -${on ? 'D' : 'I'} INPUT -i lo -m connmark --mark 7 -j DROP`); // both ways: everything here arrives over lo
	const late = n => async () => { results[n].late = {toMira: sound.late('alex_mic1', 'mira_spk1'), toAlex: sound.late('mira_mic1', 'alex_spk1')}; console.log('  late', JSON.stringify(results[n].late)); };
	const slide = async (q, who, to) => { await right(q, tile(q, who)); const s = q.locator('[role=menu] [role=slider]:visible').first(); await s.focus(); await q.keyboard.press(to); await wait(q, 800); await q.keyboard.press('Escape'); await wait(q, 1500); };
	return [
		['join-first', async () => { await join(m); }],
		['join-second', async () => { await join(p); await wait(p, 4000); }, 8],
		['late', late('late'), 5],
		['mute-bar', () => press(p, 'Mute')],
		['unmute-bar', async () => { await press(p, 'Unmute'); await wait(p, 1000); }],
		['deafen', async () => { await user(p, /^Deafen/).click(); await wait(p, 1000); }],
		['undeafen', async () => { await user(p, /^Undeafen/).click(); await wait(p, 1500); }],
		['camera-on', async () => { await press(p, 'Turn on camera'); await wait(p, 4000); }],
		['camera-both', async () => { await press(m, 'Turn on camera'); await wait(p, 4000); }],
		['camera-changed', async () => { await device(p, 'Camera settings', 'Side camera'); await wait(p, 3000); }],
		['camera-order', async () => { await wait(p, 6000); await both(async (q, n) => console.log('  order', n, JSON.stringify(await q.evaluate(() => [window.__order, window.__frames, [...document.querySelectorAll('video')].map(v => [v.videoWidth, v.readyState, v.paused, v.srcObject?.getVideoTracks().map(t => t.readyState + (t.enabled ? '' : ' off') + (t.muted ? ' muted' : '')).join()].join(' '))])))); }],
		// Only when named with --only: the other person's picture after many changes (REAL_TIMES).
		['many-cameras', async () => {
			if (!process.env.REAL_TIMES) return; if (await bar(p, 'Turn on camera').count()) await press(p, 'Turn on camera'); await wait(p, 3000);
			let bad = 0; const seen = async () => { const f = (await m.evaluate(LOOK)).tiles.find(t => t.who === 'Alex')?.film; return f ? `${f.size} ${f.colour}${f.moves ? '' : ' STILL'}` : 'none'; };
			for (let i = 1; i <= +process.env.REAL_TIMES; i++) {
				await m.evaluate(() => { window.__order = []; }); await device(p, 'Camera settings', i % 2 ? 'Side camera' : 'Front camera').catch(e => console.log('  not changed', String(e.message).slice(0, 80)));
				const at = []; for (const t of [2000, 2000]) { await wait(p, t); at.push(await seen()); }
				if (!/^640x360/.test(at[1]) || / STILL/.test(at[1])) { bad++; await wait(p, 4000); at.push('8 s: ' + await seen()); const more = () => [window.__order.slice(-12), window.__frames, [...document.querySelectorAll('video')].map(v => [v.videoWidth, v.readyState, v.srcObject?.getVideoTracks().map(t => t.readyState + (t.muted ? ' muted' : '')).join()].join(' '))]; console.log('  BAD', i, JSON.stringify(at), '\n   m', JSON.stringify(await m.evaluate(more)), '\n   p', JSON.stringify(await p.evaluate(more))); } else console.log('  ok', i, at[1]);
			}
			console.log('  sizes', JSON.stringify((await m.evaluate(() => window.__order)).filter(t => /pictures|active/.test(t)))); console.log('  bad', bad, 'of', process.env.REAL_TIMES);
		}, 1],
		['camera-off', async () => { await press(p, 'Turn off camera'); await press(m, 'Turn off camera'); await wait(p, 1500); }],
		['share-picker', async () => { await press(p, 'Share your screen'); await wait(p, 1500); }, 1],
		['share-started', () => share(p, 'Screens', 'Display 1')],
		['share-watched', () => watch(m)],
		['share-label', async () => { const seen = []; for (let i = 0; i < 16; i++) { seen.push(await both(q => tile(q, 'Alex', 'screen_share').innerText().then(t => t.replace(/\s*\n\s*/g, ' ')).catch(() => '-'))); await wait(p, 500); } results['share-label'].seen = seen; console.log('  labels', JSON.stringify(seen)); }, 1],
		['share-large', async () => { await tile(m, 'Alex', 'screen_share').click(); await wait(m, 1500); }, 1],
		['share-small', async () => { await tile(m, 'Alex', 'screen_share').click(); await wait(m, 1500); }, 1],
		['share-unwatched', async () => { await right(m, tile(m, 'Alex', 'screen_share')); console.log('  menu', JSON.stringify((await m.locator('[role=menu]:visible').first().innerText()).split('\n'))); await pick(m, /^Stop watching/); await wait(m, 3000); }],
		['share-watched-again', () => watch(m)],
		['share-changed', async () => { await press(p, 'Screen share settings').catch(() => press(p, 'End screen share')); await pick(p, 'Change stream'); await share(p, 'Applications', 'Drawing'); }],
		['share-with-camera', async () => { await press(p, 'Turn on camera'); await wait(p, 3000); }],
		['share-focused', async () => { await tile(m, 'Alex', 'screen_share').click(); await wait(m, 1500); }],
		['share-unfocused', async () => { await tile(m, 'Alex', 'screen_share').click(); await wait(m, 1500); }],
		['share-elsewhere', async () => { await item(m, 'planning').click(); await wait(m, 2500); }],
		['share-back', async () => { await item(m, 'Lounge').click(); await wait(m, 2500); }],
		['share-stopped', async () => { await press(p, 'End screen share').catch(async () => { await press(p, 'Screen share settings'); await pick(p, 'Stop streaming'); }); await press(p, 'Turn off camera'); await wait(p, 1500); }],
		['share-other-way', async () => { await press(m, 'Share your screen'); await share(m, 'Screens', 'Display 2'); await watch(p); }],
		['share-other-stopped', async () => { await press(m, 'End screen share').catch(async () => { await press(m, 'Screen share settings'); await pick(m, 'Stop streaming'); }); await wait(p, 1500); }],
		['volume-none', () => slide(m, 'Alex', 'Home')],
		['volume-full', async () => { await right(m, tile(m, 'Alex')); const s = m.locator('[role=menu] [role=slider]:visible').first(); await s.focus(); for (let i = 0; i < 200 && +(await s.getAttribute('aria-valuenow')) < 100; i++) await m.keyboard.press('ArrowRight'); await wait(m, 800); await m.keyboard.press('Escape'); await wait(m, 1500); }],
		['microphone-second', () => device(p, 'Input settings', 'Microphone2'), 6],
		['speaker-second', () => device(m, 'Output settings', 'Speakers2'), 6],
		['microphone-settings', async () => { await settings(p, 'voice_video'); await p.getByRole('combobox').and(p.locator('[role=dialog] *')).first().click(); await wait(p, 600); await p.getByRole('option').filter({hasText: 'Microphone1'}).first().click(); await wait(p, 900); }, 3],
		['microphone-saved', async () => { await p.getByRole('button', {name: 'Save changes'}).locator('visible=true').first().click(); await wait(p, 1500); await clean(p); await item(p, 'Lounge').click(); }, 6],
		['speaker-first', () => device(m, 'Output settings', 'Speakers1'), 6],
		['left', () => leave(p)],
		['joined-again', async () => { await join(p); await wait(p, 2000); }],
		['net-gone', async () => { net(false); await wait(p, 6000); }, 1],
		['net-back', async () => { net(true); await wait(p, 6000); }, 6],
		['net-back-later', () => wait(p, 15000), 5],
		['camera-before-reload', async () => { if (await bar(p, 'Turn on camera').count() === 0) await join(p); await press(p, 'Turn on camera'); await wait(p, 3000); }],
		['reloaded', async () => { await p.reload(); await wait(p, 7000); }],
		['reloaded-call', async () => { await join(p); await wait(p, 3000); }],
		['other-reloaded', async () => { await m.reload(); await wait(m, 7000); await join(m); await wait(m, 3000); }],
		['both-left', async () => { await leave(p); await leave(m); }],
		['private-ringing', async () => { await home(p); await openDm(m, 'Alex'); await m.locator('[data-flx^="channel.channel-header"]').getByRole('button', {name: 'Start voice call'}).first().click(); await wait(m, 1500); const b = m.getByRole('dialog').getByRole('button', {name: 'Start voice call'}); if (await b.count()) await b.click(); await wait(m, 1500); }, 2],
		['private-taken', async () => { await p.getByRole('button', {name: /^Accept/}).first().click(); await wait(p, 5000); }, 6],
		['private-camera', async () => { await openDm(p, 'Mira'); await press(p, 'Turn on camera'); await wait(p, 3500); }],
		['private-hung-up', async () => { await leave(p); await wait(p, 2000); }],
		['private-over', async () => { await leave(m); }, 2],
	];
};
