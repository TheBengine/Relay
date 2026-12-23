// What is expected stands in scrolling.json and was written by the original
// Scroller.tsx, ScrollManager.ts... in this browser: `ORACLE=<bundle>` runs the
// same scripts against a page made from the source and saves what it saw.
import fs from 'node:fs'; import path from 'node:path';
import {test, is, page, log} from './harness.mjs';
const assets = path.join(process.env.RW_HOME ?? '/tmp/rw/kit', 'web/assets');
const sheet = fs.readdirSync(assets).filter(f => f.endsWith('.css')).find(f => fs.readFileSync(path.join(assets, f), 'utf8').includes('module__scrollerWrap'));
if (process.env.ORACLE) await page.route('**/ui_base_tests.js', r => r.fulfill({path: process.env.ORACLE, contentType: 'text/javascript'}));
if (process.env.ORACLE) { await page.reload(); await page.evaluate(async () => { window.t = await import('/ui_base_tests.js'); }); }
const styles = () => page.evaluate(async href => { if (document.querySelector('link')) return; document.body.style.margin = 0; document.documentElement.classList.add('window-focused');
	const link = Object.assign(document.createElement('link'), {rel: 'stylesheet', href}); document.head.append(link); await new Promise(r => link.onload = link.onerror = r); }, `/web/assets/${sheet}`);
await styles();
const file = new URL('./scrolling.json', `file://${process.cwd()}/crates/ui-base-tests/run/`), known = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file)) : {};
/** Runs the steps, each `[name, action]`, and compares what `see` answers after each. */
const same = async (name, steps, see) => { const seen = {}; for (const [step, act] of steps) { await act(); seen[step] = await see(); }
	if (process.env.ORACLE) { known[name] = seen; fs.writeFileSync(file, JSON.stringify(known, null, '\t') + '\n'); return; }
	const wrong = Object.keys(seen).filter(step => JSON.stringify(seen[step]) !== JSON.stringify(known[name]?.[step])); if (wrong.length) throw Error(wrong.slice(0, 6).map(step => `${step}\n     got  ${seen[step]}\n     want ${known[name]?.[step]}`).join('\n     ')); };
const wait = ms => page.waitForTimeout(ms);
const frames = (n = 2) => page.evaluate(async n => { while (n--) await new Promise(requestAnimationFrame); }, n);
const cmd = detail => page.evaluate(detail => { dispatchEvent(new CustomEvent('cmd', {detail})); }, detail);
/** Position, thumb and whether the track shows. */
const look = () => page.evaluate(() => { const s = document.querySelector('.mine'), thumb = document.querySelector('[data-scroller-thumb]'), track = thumb?.parentElement;
	return [s.scrollTop || s.scrollLeft, thumb?.getAttribute('style') ?? '', track ? track.style.pointerEvents : 'none'].join(' | '); });
const markup = () => page.evaluate(() => document.querySelector('main > div').innerHTML.replace(/(<div id="row-).*?(<\/div>)(?=<\/div>)/s, 'ROWS').replace(/ class=""/g, ''));

const see = async () => `${await look()} ${await log()}`.trim();
const doing = c => [c, async () => { await cmd(c); await frames(3); }];
const mouse = page.mouse;

await test('scroller', async () => {
	await styles();
	await same('scroller', [
		['markup', async () => { await mouse.move(600, 600); await frames(3); }],
	], async () => [await markup(), await log()].join('\n'));
	await same('scroller moves', ['to 100', 'to 99999', 'to -5', 'forward', 'back', 'end', 'start', 'nearest 3', 'nearest 9', 'nearest 2', 'center 20', 'top 20', 'bottom 20', 'merge 40', 'rows 10', 'rows 3', 'estimate 900', 'to 77.5', 'rows 40'].map(doing), see);
	await same('scroller pointer', [
		['hover', async () => { await cmd('to 300'); await wait(1100); await mouse.move(150, 100); await frames(3); }],
		['wheel', async () => { await mouse.wheel(0, 120); await wait(300); }],
		['wheel on the track', async () => { await mouse.move(297, 180); await mouse.wheel(0, 50); await wait(300); }],
		['press the track', async () => { await mouse.down(); await frames(); await mouse.up(); await frames(); }],
		['take the thumb', async () => { await cmd('to 0'); await frames(3); await mouse.move(297, 10); await mouse.down(); await frames(); }],
		['drag it', async () => { await mouse.move(297, 60); await frames(3); }],
		['drag it out of the box', async () => { await mouse.move(600, 90); await frames(3); }],
		['drag it too far', async () => { await mouse.move(600, 690); await frames(3); }],
		['let go', async () => { await mouse.up(); await frames(3); }],
		['leave', async () => { await mouse.move(600, 600); await wait(1200); }],
	], async () => [await see(), await page.evaluate(() => document.body.getAttribute('style') + ' ' + document.querySelector('.mine').className)].join(' | '));
	await same('scroller keys', ['ArrowDown', 'a', 'End', ' '].flatMap(key => ['.mine', '.mine button'].map(on => [`${key} on ${on}`, () => page.locator(on).first().press(key)])), log);
});
await test('scroller glides', async () => {
	await styles(); await frames(3); await log();
	await same('scroller glides', [
		['to the end', async () => { await cmd('glide 9999'); await frames(4); }],
		['is there', () => wait(1500)],
		['another takes over', async () => { await cmd('glide 0'); await frames(5); await cmd('glide 500'); await wait(1500); }],
		['stopped', async () => { await cmd('glide 0'); await frames(3); await cmd('stop'); await wait(600); }],
		['wheel stops it', async () => { await cmd('to 1000'); await wait(100); await mouse.move(150, 100); await cmd('glide 0'); await frames(3); await mouse.wheel(0, 1); await wait(600); }],
	], async () => { const top = await page.evaluate(() => document.querySelector('.mine').scrollTop); return `${top === 0 ? 'start' : top >= 1000 ? 'end' : top === 500 ? 500 : 'between'} ${await log()}`; });
}, {page: 'scroller'});
await test('scroller-horizontal', async () => {
	await styles(); await mouse.move(600, 600); await frames(3);
	await same('scroller-horizontal markup', [['markup', () => frames()]], markup);
	await same('scroller-horizontal', [
		['wheel', async () => { await mouse.move(150, 20); await mouse.wheel(0, 120); await wait(300); }], doing('nearest 30'), doing('end'),
	], see);
});

await test('virtual list', async () => {
	await styles(); await mouse.move(600, 600); await frames(4);
	const step = (c, after = 4) => [c, async () => { await cmd(c); await frames(after); }];
	const settle = name => [name, () => wait(250)];
	await same('virtual list', [
		['at first', () => frames()], step('to 200'), settle('200 at rest'), step('to 3000'), settle('3000 at rest'), step('grow 45'), step('to 2900'), settle('2900 at rest'),
		step('to 2600'), settle('2600 at rest'), step('grow 2'), step('to 0'), settle('0 at rest'), step('to 99999'), settle('end at rest'), step('count 60'), settle('60 at rest'), step('count 90'), step('count 0'), step('count 5'),
		['wheel down', async () => { await cmd('count 200'); await cmd('to 0'); await wait(250); await mouse.move(150, 150); for (let i = 0; i < 12; i++) { await mouse.wheel(0, 250); await wait(30); } await wait(300); }],
		['wheel up', async () => { for (let i = 0; i < 12; i++) { await mouse.wheel(0, -200); await wait(30); } await wait(300); }],
	], () => page.evaluate(() => { const list = document.querySelector('#list'); return `${document.querySelector('.mine').scrollTop} ${list.style.height} ${[...list.children].map(row => `${row.dataset.index}:${row.style.transform.slice(11, -1)}`).join(' ')}`; }));
});
