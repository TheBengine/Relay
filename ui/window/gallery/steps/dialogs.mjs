// SPDX-License-Identifier: AGPL-3.0-or-later
const named = (name, run) => Object.assign(run, {toString: () => name});
const close = 'click [data-flx="app.modal.header.button.close"]';
const cancel = 'click [data-flx="app.modal.footer.layout"] button';
/** The button of the topmost window; those below have the same. */
const on = (id) => `click #${id} >> visible=true >> nth=-1`;
const each = (ids, ...then) => ids.flatMap((id) => [`click #${id}`, ...then]);
const click = (x, y, options) => named(`click at ${x} ${y}`, (p) => p.mouse.click(x, y, options));
const size = (width, height) => named(`size ${width} ${height}`, (p) => p.setViewportSize({width, height}));
const wheel = named('wheel', async (p) => { await p.mouse.move(450, 300); await p.mouse.wheel(0, 400); await p.waitForTimeout(400); });
const back = named('back', async (p) => { await p.evaluate(() => history.back()); await p.waitForTimeout(150); });
const state = named('history', (p) => p.evaluate(() => { document.querySelector('main').dataset.history = `${history.length} ${typeof history.state?.modal}`; }));
export default {
	'dialogs/sizes': each(['small', 'medium', 'large', 'xlarge', 'fullscreen', 'own'], close),
	'dialogs/closing': [
		'click #plain', cancel, 'click #plain', 'press Escape', 'click #plain', click(20, 300), 'click #plain', click(450, 300), 'mouse 450 300', 'down', 'mouse 20 300', 'up', click(20, 300),
		'click #plain', click(20, 300, {clickCount: 2}), 'click #plain', 'wait 150', back, 'click #told', 'press Escape', click(20, 300), 'wait 150', click(20, 300), close, 'click #animated', 'press Escape', 'click #forgetful', 'press Escape',
	],
	'dialogs/back': ['click #told', 'wait 150', state, back, 'wait 150', state, back, state, cancel, 'wait 150', state, 'click #plain', 'wait 150', back, state],
	'dialogs/keyboard': [
		'focus #plain', 'press Enter', ...Array(6).fill('press Tab'), ...Array(3).fill('press Shift+Tab'), 'press Escape', 'press Tab', 'press Enter', 'press Tab', 'press Shift+Tab', 'press Escape', 'click #plain', 'press Tab', 'press Enter', 'press Escape',
	],
	'dialogs/scrolling': each(['long', 'small', 'fullscreen'], wheel, 'press Escape').concat(size(500, 300), 'click #long', wheel, size(900, 640), 'press Escape'),
	'dialogs/presets': each(['instant', 'quick', 'slide', 'slot'], 'press Escape'),
	'dialogs/parts': ['click #initial', 'press Tab', 'press Tab', 'click [data-flx="app.modal.inset-close-button.inset-close-button"]', 'press Escape', 'click #parts', close, 'press Escape', 'click #label', 'press Escape'],
	'dialogs/stacked': ['focus #open', 'press Enter', 'click #more-1', 'click #more-2', 'press Escape', 'press Escape', 'click #more-1', click(20, 300), 'press Escape', 'click #open', 'click #more-1', 'click #more-2', 'click #all-3', 'press Tab'],
	'dialogs/background': ['click #user', 'click #over-user-settings', 'press Escape', 'click #again-user-settings', 'click #channel-user-settings', 'press Escape', 'press Escape', 'click #user', 'press Escape',
		// Tab goes on in the window that is on top again.
		'click #user', 'click #over-user-settings', 'press Tab', 'press Escape', 'press Tab', 'press Tab', 'press Tab', 'press Shift+Tab', 'press Escape'],
	'dialogs/commands': [
		'click #keyed', 'click #count', 'click #b-top', 'click #b-keyed', 'click #b-update', 'click #b-other', 'click #o-top', 'click #o-counted', on('b-by-type'), 'click #o-counted', on('b-other'), on('o-all-by-type'), 'press Escape', 'press Escape',
		'click #keyed', 'click #b-other', 'click #o-key', 'press Escape', 'click #keyed', 'click #b-key',
	],
	'dialogs/fun': ['click #open', 'click #b-other', 'click #o-counted', on('b-other'), on('o-counted'), 'wait 500', 'press Escape'],
	'dialogs/alone': ['focus #show', 'press Enter', 'press Tab', 'press Escape', 'click #show', click(20, 300)],
	'dialogs/resizing': ['click #open', 'click #start', size(700, 500), size(200, 640), size(900, 640), size(700, 560), 'click #stop', 'wait 300', size(900, 640), 'click #start', 'click #stop', 'press Escape'],
};
