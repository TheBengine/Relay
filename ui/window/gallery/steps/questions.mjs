// SPDX-License-Identifier: AGPL-3.0-or-later
const primary = 'click [data-flx="app.confirm-modal.button.primary-click"] >> visible=true';
const secondary = 'click [data-flx="app.confirm-modal.button.secondary-click"] >> visible=true';
const escape = (count) => Array(count).fill('press Escape');
const copy = (at) => `click [data-flx="app.copy-link-section.button.copy"] >> nth=${at}`;
export default {
	'questions/confirm': [
		'click #says', 'press Escape', 'focus #asks', 'press Enter', 'press Tab', 'press Enter', 'press Escape', 'click #asks', primary, 'click #asks', secondary,
		'click #slow', primary, 'wait 900', 'click #slow', secondary, 'click #stays', primary, 'press Escape', 'click #tick', 'click text=Messages too', secondary, 'click #tick', 'click text=Messages too', primary,
		'click #toggle', 'click [role="switch"]', primary, 'click #second', secondary, 'click #opens', primary, 'press Escape',
	],
	'questions/alerts': [
		...['generic', 'titled', 'deferred', 'paused', 'limited', 'seconds'].flatMap((id) => [`click #${id}`, 'press Escape']), 'click #minutes', secondary, 'click #both', 'press Escape', 'click #unknown', secondary,
		'click #channel', ...escape(4), 'click #category', ...escape(4), 'click #emoji', ...escape(5), 'click #sticker', ...escape(3), 'click #voice', ...escape(4), 'click #dm', ...escape(8), 'click #dm-said', ...escape(2),
	],
	'questions/slate': ['click text=Again', 'click text=Wide', 'focus button:has-text("Busy")', 'press Enter'],
	'questions/copy-link': [copy(0), copy(1), 'wait 1500', copy(0), 'wait 1700', 'wait 1500', 'click input >> nth=0', copy(0), 'click #empty', 'wait 300'],
};
