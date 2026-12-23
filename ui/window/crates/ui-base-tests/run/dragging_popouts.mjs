// Windows of their own, compared with the present window's; also whether events and portals of `view` work there.
import {page} from './harness.mjs';
import {both} from './compare.mjs';

// Our page gets this sheet, the window opened later does not: its rules are written there instead.
await page.context().route('**/once.css', route => route.request().frame().page() === page ? route.fulfill({contentType: 'text/css', body: 'p { color: red } @media print { p { top: 0 } }'}) : route.abort());
const child = () => page.context().pages().find(other => other !== page);
const look = async () => { await page.waitForTimeout(60); const other = child(); if (!other) return 'no window';
	return other.evaluate(() => { const show = node => { if (node.nodeType === 3) return node.nodeValue; if (node.nodeType !== 1) return '';
			return `<${node.localName} ${[...node.attributes].map(a => `${a.name}="${a.value.replace(/___\w+/g, '').replace(/:\d+\//, '/')}"`).sort().join(' ')}>${[...node.childNodes].map(show).join('')}</>`; };
		return [show(document.documentElement), document.activeElement?.id ?? '', document.querySelector('#field')?.value, document.querySelector('#fixed')?.value, window.opener === null]; }); };
const there = (what, f) => [what, async () => { await f(child()); return look(); }], here = (what, f, arg) => [what, async () => { await page.evaluate(f, arg); return look(); }];
const click = id => here('click ' + id, id => document.getElementById(id).click(), id);
const css = 'button { color: rgb(1, 2, 3); }';

await both('popout', [here('theme', () => { document.documentElement.className = 'dark window-focused big'; document.documentElement.dataset.theme = 'x'; document.documentElement.style.fontSize = '20px';
		document.head.insertAdjacentHTML('beforeend', '<style id="mine">b { color: red }</style><style id="kept">i { color: red }</style><link rel="stylesheet" media="print" href="/once.css"><link rel="icon" href="data:,">'); }),
	click('open'), there('hover', w => w.hover('#inner')), there('click', w => w.click('#inner')), there('again', w => w.dblclick('#inner')), there('late', w => w.dblclick('#late')), there('type', async w => { await w.click('#field'); await w.keyboard.type('ab c'); }),
	there('fixed', async w => { await w.click('#fixed'); await w.keyboard.type('x'); }), there('wheel', async w => { await w.hover('#scrolls'); await w.mouse.wheel(0, 30); await w.waitForTimeout(150); }), there('keys', async w => { await w.focus('#inner'); await w.keyboard.press('Enter'); await w.keyboard.press('Tab'); }),
	click('title'), here('theme changes', () => { document.documentElement.className = 'light'; delete document.documentElement.dataset.theme; }), here('no classes', () => { document.documentElement.removeAttribute('class'); }),
	here('sheets', () => { document.querySelector('#kept').textContent = 'i { color: blue }'; document.querySelector('#mine').textContent = 'none'; document.head.append(Object.assign(document.createElement('style'), {id: 'new', textContent: 'u {}'})); }),
	here('sheet text', () => { document.querySelector('#new').firstChild.data = 'u { top: 0 }'; }), here('sheet gone', () => { document.querySelector('#kept').remove(); document.querySelector('#new').id = 'mine'; document.querySelector('#mine').remove(); }),
	click('open'), there('after another opening', w => w.click('#inner')), ['closed by the user', async () => { await child().close(); await page.waitForTimeout(150); return look(); }], click('open'), there('click', w => w.click('#inner')),
	['another page', async () => { await child().goto(new URL('/other', page.url()).href).catch(() => {}); await page.waitForTimeout(300); return look(); }], here('no more windows', () => { window.open = () => null; }), click('open')],
	{css, has: ['closed 1 blocked', 'closed 2 closed', 'closed 1 replaced', 'wheel', 'double', 'refused', 'above', 'data-popout-mirror', 'data-layers']});
await both('popout_titlebar', [click('open'), there('pin', w => w.click('[data-flx$=always-on-top]')), there('unpin', w => w.click('[data-flx$=always-on-top]')), ['restore', async () => { await child().click('[data-flx$=button\\.restore]').catch(() => {}); return look(); }], click('open')], {has: ['restore', 'Pop back in']});
