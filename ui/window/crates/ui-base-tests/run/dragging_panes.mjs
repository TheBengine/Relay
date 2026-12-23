// Panes the user pulls at, compared with the present window's own.
import {test, is, page, oracle} from './harness.mjs';
import {both, press} from './compare.mjs';

const css = `body { margin: 0; } [data-resizable-pane-edge], [data-floating-pane-resize-edge] { position: absolute; width: 10px; height: 10px; padding: 0; border: 0; left: 45%; top: 45%; }
	[data-flx=test\\.side] { position: absolute; left: 0; width: 6px; height: 300px; } [role=separator][tabindex] { position: absolute; right: -3px; width: 6px; height: 300px; }
	${['left', 'right', 'top', 'bottom'].map(side => ['resizable-pane', 'floating-pane-resize'].map(kind => `[data-${kind}-edge*=${side}] { ${side}: 0; ${{right: 'left', bottom: 'top'}[side] ?? 'x'}: auto; }`).join(' ')).join(' ')}`;
let hand;
const down = (what, options) => ['down on ' + what, async () => { const at = await page.locator(what).boundingBox(); hand = [at.x + 3, at.y + 3]; await page.mouse.move(...hand); await page.mouse.down(options); }];
const by = (x, y) => [`by ${x} ${y}`, () => page.mouse.move(hand[0] + x, hand[1] + y)];
const up = ['up', () => page.mouse.up()], double = what => ['twice on ' + what, () => page.dblclick(what, {position: {x: 3, y: 3}})];
const run = (what, f, ...args) => [what, () => page.evaluate(f, ...args)];
const pull = (what, ...moves) => [down(what), ...moves.map(m => by(...m)), up], edge = name => `[data-resizable-pane-edge=${name}]`;
const focus = what => ['focus ' + what, () => page.focus(what)];
const keys = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Shift+ArrowLeft', 'Shift+ArrowDown', 'End', 'ArrowRight', 'Home', 'a', 'Delete'].map(press);

await both('pane', [...pull(edge('bottom-right'), [30, 20], [60.5, -40], [900, 900]), ...pull(edge('top-left'), [-50, -30], [500, 500]), ...pull(edge('left'), [-20, 90]), ...pull(edge('top'), [40, -10]), double(edge('bottom')),
	focus(edge('right')), ...keys, focus(edge('top-left')), ...keys, focus(edge('bottom')), ...keys, press('Enter'), down(edge('right')), by(25, 0), run('blur', () => window.dispatchEvent(new Event('blur'))), by(80, 0), up,
	down(edge('right')), by(-15, 0), press('ArrowLeft'), press('Backspace'), up, down(edge('right'), {button: 'right'}), by(9, 9), ['up', () => page.mouse.up({button: 'right'})], ['smaller window', () => page.setViewportSize({width: 600, height: 400})],
	['larger window', () => page.setViewportSize({width: 1000, height: 700})], ['reset', () => page.click('#reset')], ...pull(edge('right'), [33, 0]), down(edge('right')), by(50, 0)], {css, has: ['is-resizing', 'nwse-resize', 'finish', '{\\"width\\":']});
await both('pane_snaps', [...pull(edge('bottom-left'), [-30, 20], [-60, 40], [-90, 60], [300, -300]), focus(edge('left')), ...keys, double(edge('left'))], {css, stored: {pane: '{"width":251,"height":180}'}, has: ['253']});
for (const [name, value] of Object.entries({order: '{"height":180,"width":251}', more: '{"width":251,"height":180,"x":1}', broken: '{"width":251', negative: '{"width":-1,"height":5}', small: '{"width":1,"height":5e3}', kept: '{"width":251.5,"height":180}'}))
	await both('pane_stored_' + name, [], {shown: 'pane', css, stored: {pane: value}});
await both('pane_larger_text', [run('larger', () => { document.documentElement.style.fontSize = '20px'; window.dispatchEvent(new Event('resize')); }), ...pull(edge('top-left'), [-50, -30])], {shown: 'pane', css});
const grip = '[data-flx$=grip]', floating = name => `[data-floating-pane-resize-edge=${name}]`;
await both('pane_floats', [...pull(floating('left'), [5, 5]), double(floating('right')), focus(grip), press('ArrowLeft'), double(grip), press('a'), ...pull(floating('bottom-right'), [1, 1])], {css, has: ['start left', 'double', 'key ArrowLeft']});
await both('pane_side', [...pull('[data-flx=test\\.side]', [-40, 0], [-300, 0]), by(5, 5), ...pull('[data-flx=test\\.side]', [100, 0]), down('[data-flx=test\\.side]'), by(3, 3)], {css, has: ['side 340']});
const line = '[role=separator]';
await both('pane_sidebar', [...pull(line, [40, 0], [900, 0]), ...pull(line, [-60.5, 0]), double(line), focus(line), ...keys, press('Shift+ArrowRight'), press('End'), press('Home'), down(line), by(70, 0), run('blur', () => window.dispatchEvent(new Event('blur'))), by(90, 0), up,
	run('from right to left', () => { document.documentElement.dir = 'rtl'; }), press('ArrowRight'), run('back', () => { document.documentElement.dir = ''; }),
	['another window', () => page.evaluate(async () => { const other = document.createElement('iframe'); document.body.append(other); other.contentWindow.localStorage.setItem('fluxer:ui:sidebar-width', ' 0x100 '); await new Promise(r => setTimeout(r, 50)); other.remove(); })], down(line), by(20, 0)],
	{css, has: ['sidebar-resizing', '30rem', '16rem']});

await test('pane_numbers', async () => { await oracle('dragging'); const [want, got] = await page.evaluate(() => { let seed = 7; const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
	const all = Array.from({length: 3000}, () => Array.from({length: 16}, random)); return [all.map(n => o.numbers(n)), all.map(n => [...t.numbers(n)])]; });
	want.forEach((numbers, n) => { if (numbers.some((x, i) => Math.abs(x - got[n][i]) > 1e-9)) is(got[n], numbers, 'case ' + n); }); }, {page: false});
