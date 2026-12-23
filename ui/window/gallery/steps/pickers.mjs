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
/** One step, where what stands on the page moves for a moment. */
const andWait = (how, what, ms = 500) => Object.assign(async (p) => {
	await p.locator(what).first()[how]();
	await p.waitForTimeout(ms);
}, {toString: () => `${how} ${what} and wait`});
/** The scrollbar takes its size from a frame of the opening animation; scrolling has it measured again. */
const editSticker = Object.assign(async (p) => {
	await p.locator('[data-flx$="action-button.edit"]').first().click();
	await p.waitForTimeout(500);
	await p.mouse.move(450, 300);
	await p.mouse.wheel(0, 40);
	await p.waitForTimeout(300);
	await p.mouse.wheel(0, -40);
	await p.waitForTimeout(300);
}, {toString: () => 'open and scroll'});
const emoji = (name) => `[role=gridcell][aria-label="${name}"]`;
const sticker = '[data-flx$="sticker-button.sticker-click"]', meme = (name) => `[aria-label="Send saved media ${name}"]`;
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
	'pickers/stickers': [...open, `hover ${sticker} >> nth=1`, 'wait 300', wheel(600), wheel(-900), `right ${sticker} >> nth=1`, 'wait 300', 'press Escape', 'wait 200', 'click [data-flx$="toggle-category.button"] >> nth=0', 'wait 300', `click ${sticker} >> nth=0`, 'wait 300'],
	'pickers/stickers-search': [...open, 'type dog', 'wait 300', 'press ArrowDown', 'press Enter', 'wait 300', 'click #open', 'wait 300', 'type zzzz', 'wait 300'],
	'pickers/stickers-keys': [...open, 'press ArrowDown', 'press ArrowRight', 'press ArrowDown', 'press Shift+Enter', 'wait 200'],
	'pickers/memes': [...open, 'wait 500', `hover ${meme('Laughing cat')}`, 'wait 300', `hover ${meme('Test card')}`, 'wait 300', `hover ${meme('One note')}`, 'wait 300', ...[1, 2, 3, 4, 0].flatMap((n) => [`click [data-flx$="filter-pill.filter-change.button"] >> nth=${n}`, 'wait 400'])],
	'pickers/memes-search': [...open, 'type cat', 'wait 400', 'press ArrowDown', 'press ArrowRight', 'wait 200', 'click [data-flx$="clear-button"]', 'wait 300', 'type zzzz', 'wait 300'],
	'pickers/memes-keys': [...open, 'press ArrowDown', 'press ArrowDown', 'press ArrowRight', 'wait 200'],
	'pickers/memes-change': [
		...open, `hover ${meme('Laughing cat')}`, 'wait 300', 'click [data-flx$="button.edit"] >> nth=0', 'wait 500', 'click [data-flx$="input.text"]', 'press Control+a', 'type New name', 'click [data-flx$="button.save"]', 'wait 600', 'click #open', 'wait 400',
		`hover ${meme('New name')}`, 'wait 300', 'hover [data-flx$="button.delete"] >> nth=0', 'wait 300', 'click [data-flx$="button.delete"] >> nth=0', 'wait 600', 'press Enter', 'wait 600',
	],
	'pickers/gifs': [...open, 'wait 600', 'hover [data-grid-item="trending"]', 'wait 300', 'click [data-grid-item="trending"]', 'wait 900', wheel(300), 'wait 300', 'click [data-flx$="go-to-default-view"]', 'wait 500', 'click [data-grid-item="hello"]', 'wait 900'],
	'pickers/gifs-search': [...open, 'type cat', 'wait 900', 'press ArrowDown', 'press ArrowDown', 'wait 200', wheel(3000), 'wait 300', 'click [data-flx$="suggestion-tag.set-search-term.button"] >> nth=0', 'wait 900', 'press Escape', 'wait 200'],
	'pickers/gifs-keys': [...open, 'wait 600', 'press ArrowDown', 'press ArrowRight', 'press Enter', 'wait 900'],
	'pickers/gifs-change': [
		...open, 'wait 600', 'click [data-grid-item="trending"]', 'wait 900', 'hover [data-grid-item] >> nth=0', 'wait 300', 'hover [data-flx$="favorite-button.favorite-click"] >> nth=0', 'wait 300', 'click [data-flx$="favorite-button.favorite-click"] >> nth=0', 'wait 600', 'click [data-flx$="favorite-button.favorite-click"] >> nth=0', 'wait 600',
		'click [data-flx$="go-to-default-view"]', 'wait 500', 'click [data-grid-item="favorites"]', 'wait 600', 'hover [data-flx$="open-import"]', 'wait 400', 'click [data-flx$="open-import"]', 'wait 500', 'click textarea', 'type https://giphy.com/gifs/a nonsense', 'wait 200',
	],
	'pickers/info': ['wait 100', 'hover #plain', 'wait 900', 'click #plain', 'wait 500', 'press Escape', 'wait 1200', 'click #own', 'wait 600', 'press Escape', 'wait 1200', 'click #closed', 'wait 600', 'press Escape', 'wait 1200', 'click #gone', 'wait 600', 'press Escape', 'wait 1200'],
	'pickers/save-media': ['click #save', 'wait 400', 'click [data-flx$="input.text--3"]', 'type cat', 'press Enter', 'type dog', 'click [data-flx$="button.add-tag"]', 'click [data-flx$="remove-tag"] >> nth=0', 'click [data-flx$="input.text"]', 'press Control+a', 'press Backspace', 'type  New ', 'click [data-flx$="button.save"]', 'wait 600'],
	'pickers/community-emojis': [
		'wait 300', andWait('hover', '[data-flx$="list-uploader"]'), 'hover [data-flx$="delete-button--2"] >> nth=1', 'wait 300', 'hover [data-flx$="grid-avatar"] >> nth=0', 'wait 300',
		'right [data-flx$="card--2"] >> nth=0', 'wait 300', 'press Escape', 'wait 300', andWait('click', '[data-flx$="delete-button--2"]'), 'click [data-flx$="button.primary-click"]', 'wait 600',
		'click [data-flx$="delete-button--2"] >> nth=1', 'wait 500', 'click [data-flx$="button.primary-click"]', 'wait 600',
	],
	'pickers/community-emojis-rename': [
		'wait 300', 'click [data-flx$="grid-name-button"] >> nth=0', 'wait 500', 'press Control+a', 'type a', 'wait 100', 'type b-c d_1', 'wait 200', 'click [data-flx$="button.submit"]', 'wait 600',
		'click [data-flx$="grid-name-button"] >> nth=1', 'wait 500', 'type x', 'press Enter', 'wait 600',
	],
	'pickers/community-stickers': [
		'wait 500', 'hover [data-flx$="sticker-image"] >> nth=0', 'wait 300', 'hover [data-flx$="action-button.edit"] >> nth=0', 'wait 300', 'right [data-flx$="sticker-image"] >> nth=0', 'wait 300', 'press Escape', 'wait 300',
		'click [data-flx$="action-button.delete"] >> nth=0', 'wait 500', 'click [data-flx$="button.primary-click"]', 'wait 600',
	],
	'pickers/community-stickers-edit': [
		'wait 500', editSticker, 'press Control+a', 'type x', 'type yz ', 'click [data-flx$="input.text--3"]', 'type more', 'press Enter', 'click [data-flx$="remove-tag"] >> nth=0', 'wait 200',
		'click [data-flx$="button.save"]', 'wait 600',
	],
	'pickers/add-sticker': [
		'click #large', 'wait 600', 'click [data-flx$="button.save"]', 'wait 800', 'press Escape', 'wait 500', 'press Escape', 'wait 500',
		'click #small', 'wait 600', 'press Control+a', 'type Red dot ', 'click [data-flx$="button.save"]', 'wait 1200',
	],
};
