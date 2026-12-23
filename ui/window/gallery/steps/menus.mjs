// SPDX-License-Identifier: AGPL-3.0-or-later
const named = (name, run) => Object.assign(run, {toString: () => name});
const open = (x, y) => named(`right at ${x} ${y}`, (p) => p.mouse.click(x, y, {button: 'right'}));
const item = (name) => `[role^="menuitem"]:has-text("${name}")`;
const wait = (ms) => named(`wait ${ms}`, (p) => p.waitForTimeout(ms));
/** Slowly enough to be seen moving, and not to one place at once. */
const glide = (x, y, steps = 12) => named(`glide to ${x} ${y}`, async (p) => {
	await p.mouse.move(x, y, {steps});
	await p.waitForTimeout(150);
});
/** Onto an item and a little further, as a hand does. */
const onto = (name) => named(`onto ${name}`, async (p) => {
	const box = await p.locator(item(name)).last().boundingBox();
	await p.mouse.move(box.x + 20, box.y + 10, {steps: 3});
	await p.mouse.move(box.x + 26, box.y + 13, {steps: 3});
	await p.waitForTimeout(250);
});
const wheel = (y) => named(`wheel ${y}`, async (p) => {
	await p.mouse.wheel(0, y);
	await p.waitForTimeout(150);
});
const keys = (...all) => all.map((key) => `press ${key}`);
/** Past the time in which typed letters belong together. */
const pause = wait(600);
export default {
	'menus/plain': [open(300, 200), `hover ${item('Edit')}`, `hover ${item('Open')}`, 'mouse 700 500', `hover ${item('Stay open')}`, 'down', 'up', `click ${item('Edit')}`, 'focus #area', open(100, 300), 'press ArrowDown', 'press Enter'],
	'menus/dismiss': [
		open(300, 200), 'press Escape', 'focus #area', open(300, 200), 'press Tab', 'press Escape',
		open(300, 200), wait(550), 'mouse 700 500', 'down', 'up', open(300, 200), wait(550), 'mouse 20 10', 'down', 'up',
		open(300, 200), wait(550), open(500, 300), open(300, 200), 'press ArrowLeft', open(300, 200), 'press Shift+Tab',
		open(300, 200), 'press ArrowRight', 'press ArrowDown', 'press Tab', 'press Tab', 'press Escape',
	],
	'menus/keys': [
		open(300, 200), ...keys('ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowUp', 'End', 'ArrowDown', 'ArrowUp', 'Home'), pause,
		'press b', 'press b', 'press b', pause, 'press b', 'press l', 'press u', 'press e', 'press Space', 'press s', pause,
		'press d', pause, 'press x', 'press q', `hover ${item('Cut')}`, 'down', 'up', 'press Enter', 'press Space', 'press ArrowDown', 'press Shift+Enter',
		open(300, 200), 'press ArrowUp', 'press ArrowUp', 'press Space', open(300, 200), 'press ArrowDown', 'press ArrowDown', 'press Space',
	],
	'menus/groups': [open(300, 100), `hover ${item('Mute')}`, `hover ${item('Not now')}`, `hover ${item('Own label')}`, `hover ${item('Delete channel')}`, `hover ${item('Delete all')}`, 'press c', open(300, 100), `click ${item('Own label')}`, open(300, 100), `click ${item('Delete channel')}`],
	'menus/ticks': [
		open(300, 100), `click ${item('Show names')}`, `click ${item('Sound')}`, `hover ${item('Fixed')}`, 'down', 'up', `click ${item('mentions')}`, `click ${item('mentions')}`,
		`hover ${item('Not this')}`, 'down', 'up', `click ${item('none')}`, `click ${item('Close after')}`, open(300, 100), `click ${item('Bell')}`,
	],
	'menus/ticks-keys': [open(300, 100), ...keys('ArrowDown', 'Space', 'Enter', 'ArrowDown', 'Space', 'ArrowDown', 'Space', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'Enter', 'ArrowDown', 'Space', 'End', 'Enter')],
	'menus/nested-mouse': [
		open(200, 100), onto('First'), onto('Invite to'), onto('Garden'), onto('More'), onto('Cellar'), onto('Office'), onto('Last'), onto('Invite to'), onto('Mute'), onto('For an hour'),
		onto('Closed'), onto('Invite to'), onto('Office'), glide(700, 500), onto('More'), onto('Attic'), 'down', 'up',
	],
	'menus/nested-triangle': [
		open(200, 100), onto('Invite to'), glide(700, 400), onto('Invite to'), glide(430, 200, 4), onto('First'), onto('Invite to'), glide(100, 160), onto('Last'), onto('Mute'), glide(450, 215, 3), onto('For an hour'),
	],
	'menus/nested-keys': [
		open(200, 100), ...keys('ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowLeft', 'Enter', 'End', 'Enter', 'ArrowUp', 'ArrowLeft', 'ArrowLeft', 'ArrowDown', 'ArrowRight', 'ArrowLeft', 'Enter'),
		...keys('ArrowDown', 'ArrowRight', 'Enter'), pause, 'press i', pause, 'press ArrowRight', 'press o', pause, 'press Tab', 'press Tab', 'press ArrowUp', 'press ArrowRight', 'press Shift+Tab', 'press ArrowRight', 'press ArrowDown', 'press Enter',
	],
	'menus/nested-escape': [open(200, 100), onto('Invite to'), onto('More'), 'press Escape', open(200, 100), ...keys('ArrowDown', 'ArrowDown', 'ArrowRight', 'Escape'), open(200, 100), wait(550), onto('Invite to'), onto('More'), 'mouse 700 500', 'down', 'up'],
	'menus/nested-edges': [
		open(845, 100), onto('Invite to'), onto('More'), onto('Cellar'), 'press Escape', open(560, 530), onto('Invite to'), onto('More'), 'press Escape', open(40, 500), onto('Mute'), onto('For an hour'), 'press ArrowLeft', 'press ArrowUp', 'press ArrowRight', 'press ArrowDown',
	],
	'menus/nested-click': [
		open(200, 100), onto('Invite to'), 'down', 'up', wait(150), 'down', 'up', wait(150), onto('Office'), onto('Mute'), 'down', 'up', open(200, 100), onto('Closed'), 'down', 'up', onto('Invite to'), onto('Garden'), 'down', 'up',
	],
	'menus/edges': [[2, 30], [850, 30], [2, 565], [850, 565], [430, 565], [850, 300], [430, 30]].flatMap(([x, y]) => [open(x, y), 'press Escape']),
	'menus/long': [open(300, 200), 'press End', 'press Home', 'press ArrowUp', 'press ArrowDown', wheel(300), `hover ${item('Row 9 ')}`, 'press ArrowDown', 'press r', 'press Enter'],
	'menus/long-submenu': [open(300, 200), onto('Forward to'), onto('Row 5 '), wheel(400), 'press End', 'press ArrowLeft', 'press ArrowRight', 'press ArrowUp'],
	'menus/commands': [
		'click #own', 'press Escape', 'click #below', 'press Escape', 'click #above-right', 'press Escape', 'click #above-left', 'press Escape', 'click #beside', 'press Escape',
		'click #centre', 'press Escape', 'click #point', wait(550), 'mouse 700 500', 'down', 'up', 'click #soon', 'click #own', wait(800),
	],
	'menus/commands-keys': ['#own', '#below', '#centre', '#point'].flatMap((id) => [`focus ${id}`, 'press Enter', 'press ArrowDown', 'press Escape']),
	'menus/tracking': ['click #track', wait(500), 'press Escape'],
	'menus/data': [
		open(300, 60), `hover ${item('With a hint')}`, `click ${item('Compact')}`, `click ${item('Large')}`, onto('Move to'), onto('Folder'), onto('One'), 'press Escape',
		open(300, 60), onto('Move to'), onto('Top'), 'down', 'up', open(300, 60), onto('Move to'), 'down', 'up', open(300, 60), `click ${item('Edit')}`,
	],
	'menus/search': [open(300, 100), onto('Search the web'), 'press Home', wait(150), 'press ArrowRight', 'press ArrowDown', 'press Enter', open(300, 100), 'press ArrowDown', 'press Enter', 'press Escape'],
	'menus/sliders': [open(300, 100), ...keys('ArrowDown', 'ArrowDown', 'ArrowRight', 'PageUp', 'Home', 'ArrowLeft', 'End', 'ArrowDown', 'ArrowRight', 'ArrowLeft', 'ArrowDown', 'ArrowRight', 'Escape')],
};
