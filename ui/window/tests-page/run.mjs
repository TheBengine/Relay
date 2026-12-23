// Drives tests-page in headless Chromium: node tests-page/run.mjs <folder made by scripts/build.sh>
import http from 'node:http'; import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module';
const {chromium} = createRequire(process.env.NODE_PATH ? process.env.NODE_PATH + '/' : import.meta.url)('playwright');
const dir = path.resolve(process.argv[2]), types = {js: 'text/javascript', wasm: 'application/wasm', html: 'text/html'};
const server = http.createServer((q, r) => { const f = path.join(dir, q.url === '/' ? 'none' : q.url);
	if (q.url === '/') return r.end('<!doctype html><body><main></main>');
	r.setHeader('content-type', types[f.split('.').pop()] ?? 'text/plain'); fs.createReadStream(f).on('error', () => r.writeHead(404).end()).pipe(r); }).listen(0);
await new Promise(r => server.on('listening', r));
const browser = await chromium.launch(), page = await browser.newPage(); const errors = [];
page.on('pageerror', e => errors.push(e.stack)); page.on('console', m => m.type() === 'error' && errors.push(m.text()));
await page.goto(`http://127.0.0.1:${server.address().port}/`);
await page.evaluate(async () => { const m = await import('/tests_page.js'); await m.default(); window.t = m; });
let failed = 0; const only = process.argv[3];
const test = async (name, f) => { if (only && only !== name) return; errors.length = 0; await page.evaluate(n => { t.take_log(); t.show(n, document.querySelector('main')); }, name); 
	try { await f(); if (errors.length) throw Error(errors.join('\n')); console.log('ok   ' + name); } catch (e) { failed++; console.log('FAIL ' + name + '\n     ' + String(e.message ?? e).slice(0, 900) + '\n' + errors.join('\n').slice(0, 1500)); }
	await page.evaluate(() => t.clear()).catch(() => {}); };
// The order in which an element's attributes were written says nothing.
const tidy = v => typeof v === 'string' ? v.replace(/<([\w-]+)((?: [\w:-]+="[^"]*")+)/g, (_, tag, all) => `<${tag}${all.match(/ [\w:-]+="[^"]*"/g).sort().join('')}`) : v;
const is = (a, b, what = '') => { const [x, y] = [a, b].map(v => JSON.stringify(tidy(v))); if (x !== y) throw Error(`${what}\n     got  ${x}\n     want ${y}`); };
const log = () => page.evaluate(() => t.take_log()), html = s => page.evaluate(s => document.querySelector(s).outerHTML, s), text = s => page.evaluate(s => document.querySelector(s).textContent, s);
await test('counter', async () => { is(await html('#count'), '<button id="count" class="base">Clicked 0 times</button>'); await page.click('#count'); is(await text('#count'), 'Clicked 1 time');
	await page.click('#count'); await page.click('#count'); is(await html('#count'), '<button id="count" class="base many" disabled="">Clicked 3 times</button>');
	// the page is up to date as soon as the event is over
	});
await test('list', async () => { is(await text('ul'), 'firsta:0b:0c:0last'); await page.waitForTimeout(30); is(await log(), '+a +b +c'); await page.click('[data-id=b]'); await page.fill('[data-id=c] input', 'typed'); await page.focus('[data-id=c] input');
	const order = o => page.evaluate(async o => { window.keep = [...document.querySelectorAll('li')]; t.set_order(o); await new Promise(r => setTimeout(r, 20)); return document.querySelector('ul').textContent; }, o);
	is(await order('cab'), 'firstc:0a:0b:1last'); is(await page.evaluate(() => [keep[2] === document.querySelectorAll('li')[0], document.activeElement.value, document.activeElement.parentNode.dataset.id]), [true, 'typed', 'c']); is(await log(), '');
	is(await order('xcyb'), 'firstx:0c:0y:0b:1last'); is(await log(), '-a +x +y'); is(await order(''), 'last'); is(await log(), '-x -c -y -b'); is(await order('ab'), 'firsta:0b:0last'); 
	let seed = 7; const rnd = n => (seed = seed * 16807 % 2147483647) % n; for (let i = 0; i < 200; i++) { const s = [...'abcdefghijk'].filter(() => rnd(3)).sort(() => rnd(2) - .5).join(''); const got = await page.evaluate(async o => { t.set_order(o); await 0; await 0; await 0; return [...document.querySelectorAll('li')].map(l => l.dataset.id).join('') + '|' + document.querySelector('ul').lastChild.textContent + document.querySelector('ul').firstChild.textContent; }, s); is(got, s + '|last' + (s ? 'first' : 'last'), 'order ' + i); } });
await test('effects', async () => { await page.waitForTimeout(30); is(await log(), 'insertion:parent layout:a ref layout:b ref height:9 layout:parent effect:a effect:b effect:parent'); await page.click('#hide'); is(await log(), 'unlayout:a uneffect:a unlayout:b uneffect:b off insertion:parent layout:parent effect:parent'); });
await test('portals', async () => { is(await page.evaluate(() => document.querySelector('#inner').parentNode.tagName), 'BODY'); await log(); await page.mouse.move(700, 500); await log(); await page.hover('#inner'); is(await log(), 'enter');
	await page.click('#inner'); is(await log(), 'capture inner owner middle', 'click'); is(await text('#inner'), '6'); await page.click('#inner'); await log(); is(await text('#inner'), '7'); await page.click('#inner'); is(await log(), 'capture inner', 'stopped'); await page.mouse.move(700, 500); is(await log(), 'leave'); });
await test('inside', async () => { await log(); await page.click('#bare'); is(await log(), 'tree'); });
await test('inputs', async () => { await page.waitForTimeout(20); is(await page.evaluate(() => document.activeElement.id), 'focus'); await log(); is(await page.inputValue('#pick'), 'two'); await page.focus('#digits'); is(await log(), 'blur'); await page.keyboard.press('End'); await page.keyboard.type('c1d'); is(await page.inputValue('#digits'), 'abcd'); is(await log(), 'before change before change before change'); is(await page.inputValue('#area'), 'abcd');
	await page.click('#stuck'); is(await page.isChecked('#stuck'), false); is(await log(), 'before tick'); await page.click('#round'); is(await log(), ''); await page.click('#box'); is(await page.isChecked('#box'), true); await page.selectOption('#pick', 'one'); is(await text('output'), 'abcd|true|one'); await page.click('#box'); is(await page.isChecked('#box'), false); });
await test('store', async () => { is(await log(), 'store even'); await page.click('#store'); is(await log(), 'store even'); is(await text('#store'), '2even'); await page.evaluate(() => document.querySelector('#store').dispatchEvent(new MouseEvent('dblclick', {bubbles: true}))); is(await text('#store'), '4even'); is(await log(), 'store'); });
await test('cloned', async () => { is(await log(), 'true'); is(await html('#cloned'), '<button type="button" data-size="3" data-flx="own" aria-label="new" id="cloned">hi</button>'); await page.click('#cloned'); is(await log(), 'clone'); });
await test('order', async () => is(await html('main button'), '<button type="button" data-size="4" title="rest" aria-busy="rest" lang="own">o</button>'));
await test('wrapped', async () => { is(await log(), 'falsefalse1 truetrue2 truetrue1 falsefalse0'); await page.click('#pressed'); is(await log(), 'inwards added own'); await page.click('#pressed-too'); is(await log(), 'inwards added own'); });
await test('svg', async () => { is(await html('svg'), '<svg viewBox="0 0 8 8" stroke-width="2" style="--a: 1; width: 8px;"><path d="M0 0h8" fill-rule="evenodd"></path><foreignObject><div>html</div></foreignObject></svg>'); is(await page.evaluate(() => ['svg', 'path', 'foreignObject', 'foreignObject div'].map(s => document.querySelector(s).namespaceURI.slice(-3))), ['svg', 'svg', 'svg', 'tml']); });
await test('pages', async () => { const shown = () => page.evaluate(() => [location.pathname, ...[...document.querySelectorAll('main p')].map(p => p.textContent)].join(' ')), settle = () => page.waitForTimeout(60);
	await settle(); is(await shown(), '/channels/@me me/'); is(await log(), 'guard +me'); is(await html('#link'), '<a data-flx="platform.router.react.link.a.click" id="link" class="own" href="' + await page.evaluate(() => location.origin) + '/channels/7/9" data-router-link="true">link</a>');
	await page.click('#plain'); await settle(); is(await shown(), '/channels/7/8 guild7/8 channel7/8'); is(await log(), 'guard -me +guild +channel');
	await page.click('#link'); await settle(); is(await shown(), '/channels/7/9 guild7/9 channel7/9'); is(await log(), 'guard left:8', 'the page stays, only its address differs');
	await page.evaluate(() => { t.go_back(); t.go_to('/channels/3/'); }); await settle(); is(await shown(), '/channels/3 guild3/'); is(await log(), 'guard left:9 guard left:8 -channel', 'back first, then the new page');
	await page.evaluate(() => t.go_to('/closed')); await settle(); is(await shown(), '/closed none/'); await page.goBack(); await settle(); is(await shown(), '/channels/3 guild3/');
	await page.evaluate(() => t.go_to('/nowhere')); await settle(); is(await shown(), '/nowhere none/'); is(await page.evaluate(() => { let kept; addEventListener('click', e => { kept = e.defaultPrevented; e.preventDefault(); }, {once: true}); document.querySelector('#out').click(); return kept; }), false); });
await test('many', async () => { const ms = await page.evaluate(() => { const m = document.querySelector('#many'), out = []; for (let i = 0; i < 7; i++) { const s = performance.now(); m.click(); out.push(performance.now() - s); } return out.sort((a, b) => a - b)[3]; }); is(await page.evaluate(() => document.querySelector('.row').dataset.n), '7000'); console.log(`     1,000 new rows: ${ms.toFixed(1)} ms script`); });
await browser.close(); server.close(); process.exit(failed ? 1 : 0);
