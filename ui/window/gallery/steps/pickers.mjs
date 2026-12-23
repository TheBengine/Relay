// SPDX-License-Identifier: AGPL-3.0-or-later
const wheel = (y) => Object.assign(async (p) => {
	await p.mouse.move(600, 400);
	await p.mouse.wheel(0, y);
	await p.waitForTimeout(200);
}, {toString: () => `wheel ${y}`});
const pull = (edge, x, y) => Object.assign(async (p) => {
	const box = await p.locator(`[data-resizable-pane-edge="${edge}"]`).boundingBox();
	const at = [box.x + box.width / 2, box.y + box.height / 2];
	await p.mouse.move(...at);
	await p.mouse.down();
	await p.mouse.move(at[0] + x, at[1] + y, {steps: 5});
	await p.mouse.up();
	await p.waitForTimeout(200);
}, {toString: () => `pull ${edge} ${x} ${y}`});
const emoji = (name) => `[role=gridcell][aria-label="${name}"]`;
const open = ['click #open', 'wait 400'];
export default {
	'pickers/emojis': [
		...open, `hover ${emoji('wave~1')} >> nth=0`, 'wait 200', 'mouse 20 20', wheel(600), wheel(3000), wheel(-9000),
		'click [data-flx$="toggle-category.button"] >> nth=0', 'wait 200', 'hover [data-flx$="category-click.button--6"] >> nth=3', 'wait 300', 'click [data-flx$="category-click.button--6"] >> nth=3', 'wait 300',
		'hover [data-flx$="category-click.button--5"] >> nth=1', 'wait 300', 'click [data-flx$="category-click.button--5"] >> nth=1', 'wait 300', `right ${emoji('second')}`, 'wait 300', 'press ArrowDown', 'press Escape',
		'click [data-flx$="skin-tone-picker-button.click"]', 'wait 600', 'click [aria-label="Medium skin tone"]', 'wait 600', wheel(-9000),
		`click ${emoji('second')}`, 'wait 200',
	],
	'pickers/emojis-search': [
		...open, 'type blob', 'wait 300', 'press ArrowDown', 'press ArrowRight', 'press ArrowRight', 'press ArrowLeft', 'press Shift+Enter', 'click [data-flx$="clear-button"]', 'wait 200',
		'type smil', 'wait 300', 'press ArrowDown', 'press ArrowDown', 'press ArrowDown', 'press ArrowUp', 'press Enter', 'wait 200',
		'click #open', 'wait 300', 'type zzzz', 'wait 300', 'press Escape', 'wait 200',
	],
	'pickers/emojis-size': [...open, pull('left', -150, 0), pull('top', 0, 200), pull('top-left', 400, 400), 'press Tab', 'press ArrowRight', 'wait 200'],
	'pickers/emojis-only': [...open, `hover ${emoji('dance')} >> nth=0`, 'wait 200', `click ${emoji('cat~1')} >> nth=0`, 'wait 200'],
	'pickers/role-icon': [...open, wheel(500), 'wait 200', wheel(-900), 'wait 200', `click ${emoji('cat~1')} >> nth=0`, 'wait 200'],
};
