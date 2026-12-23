// SPDX-License-Identifier: AGPL-3.0-or-later
const swatch = '[data-role="swatch"]', reset = '[data-flx="app.floating.color-picker-popover.reset-button"]';
const input = '[data-flx="ui.form.color-picker-field.input.text"]';
const part = (name) => `[data-flx="app.floating.color-picker-popover.${name}"]`;
const area = part('color-area'), hue = part('slider-track'), alpha = part('alpha-slider-track');
/** The pointer over a part of the picker, at a share of its width and height. */
const at = (css, x, y) => { const f = async (p) => { const b = await p.locator(css).boundingBox(); await p.mouse.move(b.x + b.width * x, b.y + b.height * y, {steps: 3}); }; f.toString = () => `at ${css.slice(-14, -2)} ${x} ${y}`; return f; };
const typed = (text) => [`click ${input}`, 'press Control+a', `type ${text}`];
export default {
	'color-picker/states': [`click ${input} >> nth=0`, 'press Tab', 'press Tab', 'press Tab', 'press Tab'],
	'color-picker/typing': [...typed('red'), 'click #other', ...typed('rgb(1, 200, 30)'), 'press Tab', ...typed('nothing'), 'press Tab', ...typed('#abc'), 'press Enter', ...typed('hsl(200 50% 50%)'), 'press Enter', ...typed('#11223344'), 'press Enter', ...typed('#12'), 'press Enter', `click ${input}`, 'type x', ...typed('rgba(9, 8, 7, 0.5)'), 'press Tab', ...typed('transparent'), 'press Tab'],
	'color-picker/open': [`hover ${swatch}`, `click ${swatch}`, at(area, 0.3, 0.3), at(hue, 0.5, 0.5), 'mouse 850 600'],
	'color-picker/pressing': [`hover ${swatch}`, 'down', 'mouse 850 600', `hover ${swatch}`, 'mouse 850 600', 'up', (p) => p.focus(swatch), (p) => p.keyboard.down('Enter'), (p) => p.keyboard.up('Enter'), (p) => p.mouse.move(400, 300), 'down', 'mouse 850 600', 'up', 'down', 'mouse 400 300', 'up'],
	'color-picker/closing': [`click ${swatch}`, 'press Escape', `click ${swatch}`, 'mouse 850 600', 'down', 'up', `click ${swatch}`, 'click #other >> nth=0'.replace('click', 'focus'), 'press Escape', 'press Escape', `click ${swatch}`, (p) => p.evaluate(() => document.querySelector('[role="dialog"] ~ * button, button[aria-label="Dismiss"]')?.click())],
	'color-picker/keys': ['press Tab', 'press Tab', 'press Enter', 'press ArrowRight', 'press ArrowUp', 'press Shift+ArrowLeft', 'press Shift+ArrowDown', 'press PageUp', 'press PageDown', 'press Home', 'press End', 'press Tab', 'press ArrowRight', 'press ArrowUp', 'press Shift+ArrowLeft', 'press PageUp', 'press PageDown', 'press End', 'press Home', 'press Tab', 'press Tab', 'press Tab', 'press Shift+Tab', 'press Shift+Tab', 'press Escape', 'press Space', 'press Escape', 'press Tab'],
	'color-picker/drag': [`click ${swatch}`, at(area, 0.2, 0.3), 'down', at(area, 0.6, 0.6), at(area, 1.4, -0.3), 'up', at(area, 0.5, 0.5), at(hue, 0.25, 0.5), 'down', at(hue, 0.7, 3), at(hue, 1.5, 0.5), 'up', at(area, 0.1, 0.9), 'press ArrowRight', at(part('color-thumb'), 0.5, 0.5), 'down', at(area, 0.7, 0.2), 'up', 'press Escape'],
	'color-picker/reset': [`click ${swatch}`, `hover ${reset}`, `click ${reset}`, `click ${swatch}`, `click ${reset}`],
	'color-picker/reset to default': [`click ${swatch}`, `click ${reset}`, `click ${swatch}`, at(area, 0.9, 0.1), 'down', 'up', 'press Escape'],
	'color-picker/bottom': [`click ${swatch}`],
	'color-picker/right edge': [`click ${swatch}`, (p) => p.setViewportSize({width: 700, height: 500}), (p) => p.setViewportSize({width: 900, height: 640})],
	'color-picker/no room': [(p) => p.setViewportSize({width: 900, height: 420}), `click ${swatch}`, (p) => p.setViewportSize({width: 900, height: 640})],
	'color-picker/disabled': [`hover ${swatch}`, 'press Tab', (p) => p.click(swatch, {force: true})],
	'color-picker/refuses': [...typed('red'), 'press Enter', `click ${swatch}`, at(area, 0.2, 0.3), 'down', at(area, 0.6, 0.6), 'up', 'press Escape'],
	'color-picker/changes': ['click #other', `click ${input}`, 'type 1', (p) => p.evaluate(() => document.getElementById('other').click()), 'press Tab', 'press Enter', (p) => p.evaluate(() => document.getElementById('other').click()), 'press Escape'],
	'color-picker/popover': [at(area, 0.1, 0.1), 'down', at(area, 0.5, 0.5), 'up', at(hue, 0.9, 0.5), 'down', 'up', 'press ArrowLeft', `click ${reset}`],
	'color-picker/popover alpha': [at(alpha, 0.1, 0.5), 'down', at(alpha, 0.3, 0.5), 'up', at(area, 0.1, 0.1), 'down', 'up', at(hue, 0.4, 0.5), 'down', 'up'],
	'color-picker/popover plain': ['press Tab', 'press Tab', 'press Tab', 'press ArrowLeft'],
	'color-picker/popover alpha keys': ['press Tab', 'press Tab', 'press Tab', 'press ArrowRight', 'press ArrowRight', 'press PageDown', 'press Shift+ArrowUp', 'press Home', 'press End', 'press Shift+Tab', 'press ArrowDown'],
};
